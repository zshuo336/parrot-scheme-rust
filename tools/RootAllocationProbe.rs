use parrot_scheme_rust::{Datum, ErrorKind, Root, Vm};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

struct Injected;
static ACTIVE: AtomicBool = AtomicBool::new(false);
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static REJECT: AtomicUsize = AtomicUsize::new(0);
static FAILURES: AtomicUsize = AtomicUsize::new(0);
static PERSISTENT: AtomicBool = AtomicBool::new(false);

fn reject() -> bool {
    if !ACTIVE.load(Ordering::Relaxed) {
        return false;
    }
    let index = ALLOCATIONS.fetch_add(1, Ordering::Relaxed) + 1;
    let target = REJECT.load(Ordering::Relaxed);
    if target == usize::MAX || index == target
        || (target > 0 && index > target && PERSISTENT.load(Ordering::Relaxed)) {
        FAILURES.fetch_add(1, Ordering::Relaxed);
        true
    } else {
        false
    }
}

unsafe impl GlobalAlloc for Injected {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if reject() {
            std::ptr::null_mut()
        } else {
            unsafe { System.alloc(layout) }
        }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if reject() {
            std::ptr::null_mut()
        } else {
            unsafe { System.alloc_zeroed(layout) }
        }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if reject() {
            std::ptr::null_mut()
        } else {
            unsafe { System.realloc(pointer, layout, size) }
        }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Injected = Injected;

fn main() {
    let scenario = std::env::args().nth(1).unwrap();
    let target = std::env::args().nth(2).unwrap().parse::<usize>().unwrap();
    let persistent = scenario == "persistent";
    PERSISTENT.store(persistent, Ordering::Relaxed);
    let mut vm = Vm::default();
    let pair = vm
        .import_value(&Datum::list(vec![Datum::Boolean(true)]), true)
        .unwrap();
    let vector = vm
        .import_value(&Datum::Vector(vec![Datum::Boolean(false)]), true)
        .unwrap();
    let mut held = Vec::<Root>::with_capacity(256);
    if scenario == "reuse" {
        for _ in 0..256 {
            held.push(vm.import_value(&Datum::Boolean(true), false).unwrap());
        }
        held.clear();
    }
    REJECT.store(target, Ordering::Relaxed);
    let resources = vm.resources();
    ACTIVE.store(true, Ordering::Relaxed);
    let result = (|| {
        for _ in 0..256 {
            let root = vm.import_value(&Datum::Boolean(true), false)?;
            if scenario == "reuse" {
                let clone = root.clone();
                assert!(root == clone);
                drop(root);
                let car = vm.pair_car(&pair)?;
                let cdr = vm.pair_cdr(&pair)?;
                let element = vm.vector_ref(&vector, 0)?;
                drop((clone, car, cdr, element));
            } else {
                held.push(root);
            }
        }
        Ok::<_, parrot_scheme_rust::Error>(())
    })();
    ACTIVE.store(false, Ordering::Relaxed);
    let allocations = ALLOCATIONS.load(Ordering::Relaxed);
    let failures = FAILURES.load(Ordering::Relaxed);
    if target != 0 && target != usize::MAX {
        let error = result.unwrap_err();
        assert_eq!(error.kind, ErrorKind::Resource);
        if persistent {
            assert!(error.message.is_empty());
            assert_eq!(failures, allocations - target + 1);
            assert!(failures >= 2);
        } else {
            assert_eq!(error.message, "Host root registry allocation failed");
            assert_eq!(failures, 1);
        }
    } else {
        result.unwrap();
        if target == usize::MAX {
            assert_eq!(allocations, 0);
            assert_eq!(failures, 0);
        }
    }
    assert_eq!(vm.resources(), resources);
    vm.try_collect_garbage().unwrap();
    assert_eq!(vm.write_value(&pair).unwrap(), "(#t)");
    assert_eq!(vm.write_value(&vector).unwrap(), "#(#f)");
    for root in &held {
        assert_eq!(vm.export_value(root).unwrap(), Datum::Boolean(true));
    }
    assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
    println!("{scenario}\t{target}\t{allocations}\t{failures}\ttrue");
}
