use parrot_scheme_rust::{Datum, Vm};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

struct Meter;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static WINDOW: AtomicBool = AtomicBool::new(false);
static REJECT_BYTES: AtomicUsize = AtomicUsize::new(0);
static REJECTIONS: AtomicUsize = AtomicUsize::new(0);

fn reject(bytes: usize) -> bool {
    let threshold = REJECT_BYTES.load(Ordering::Relaxed);
    if threshold != 0 && bytes >= threshold {
        REJECTIONS.fetch_add(1, Ordering::Relaxed);
        true
    } else {
        false
    }
}

fn allocated(bytes: usize) {
    let live = LIVE.fetch_add(bytes, Ordering::Relaxed) + bytes;
    if WINDOW.load(Ordering::Relaxed) {
        PEAK.fetch_max(live, Ordering::Relaxed);
    }
}

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if reject(layout.size()) {
            return std::ptr::null_mut();
        }
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            allocated(layout.size());
        }
        pointer
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if reject(layout.size()) {
            return std::ptr::null_mut();
        }
        let pointer = unsafe { System.alloc_zeroed(layout) };
        if !pointer.is_null() {
            allocated(layout.size());
        }
        pointer
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, bytes: usize) -> *mut u8 {
        if reject(bytes) {
            return std::ptr::null_mut();
        }
        let next = unsafe { System.realloc(pointer, layout, bytes) };
        if !next.is_null() {
            if bytes >= layout.size() {
                allocated(bytes - layout.size());
            } else {
                LIVE.fetch_sub(layout.size() - bytes, Ordering::Relaxed);
            }
        }
        next
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Meter = Meter;

fn main() {
    let iterations: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let held_count: usize = std::env::args()
        .nth(2)
        .unwrap_or_else(|| "0".into())
        .parse()
        .unwrap();
    let reject_bytes: usize = std::env::args()
        .nth(3)
        .unwrap_or_else(|| "0".into())
        .parse()
        .unwrap();
    let mut vm = Vm::default();
    let pair = vm
        .import_value(&Datum::list(vec![Datum::Boolean(true)]), true)
        .unwrap();
    let survivor = vm.import_value(&Datum::Boolean(true), false).unwrap();
    let clone = survivor.clone();
    drop(survivor);
    let held = (0..held_count)
        .map(|_| vm.import_value(&Datum::Boolean(true), false).unwrap())
        .collect::<Vec<_>>();
    REJECT_BYTES.store(reject_bytes, Ordering::Relaxed);
    for _ in 0..256.max(held_count * 4) {
        drop(vm.import_value(&Datum::Boolean(false), false).unwrap());
    }
    let before = vm.statistics().clone();
    let baseline = LIVE.load(Ordering::Relaxed);
    PEAK.store(baseline, Ordering::Relaxed);
    WINDOW.store(true, Ordering::Relaxed);
    let started = std::time::Instant::now();
    for _ in 0..iterations {
        let transient = vm.import_value(&Datum::Boolean(false), false).unwrap();
        let copy = transient.clone();
        drop(transient);
        assert_eq!(vm.export_value(&copy).unwrap(), Datum::Boolean(false));
        drop(copy);
    }
    let elapsed = started.elapsed();
    WINDOW.store(false, Ordering::Relaxed);
    REJECT_BYTES.store(0, Ordering::Relaxed);
    let retained = LIVE.load(Ordering::Relaxed).saturating_sub(baseline);
    let peak = PEAK.load(Ordering::Relaxed).saturating_sub(baseline);
    let after = vm.statistics();
    assert_eq!(before.collections, after.collections);
    assert_eq!(before.heap_objects, after.heap_objects);
    assert_eq!(vm.export_value(&clone).unwrap(), Datum::Boolean(true));
    for root in &held {
        assert_eq!(vm.export_value(root).unwrap(), Datum::Boolean(true));
    }
    assert_eq!(vm.write_value(&pair).unwrap(), "(#t)");
    vm.collect_garbage();
    assert_eq!(vm.write_value(&pair).unwrap(), "(#t)");
    assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
    let rejected = REJECTIONS.load(Ordering::Relaxed);
    if reject_bytes != 0 {
        assert!(rejected > 0, "allocation failure was not exercised");
    }
    eprintln!(
        "held={held_count}\trejections={rejected}\tnanoseconds={}",
        elapsed.as_nanos()
    );
    // Allocator-requested bytes, not RSS or a target-device memory guarantee.
    let passed = retained <= 32768 && peak <= 32768;
    println!("{iterations}\t{retained}\t{peak}\t{passed}");
    if !passed {
        std::process::exit(1);
    }
}
