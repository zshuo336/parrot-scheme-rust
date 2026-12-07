use parrot_scheme_rust::Vm;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Tracking;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicUsize = AtomicUsize::new(0);

fn added(bytes: usize) {
    let live = LIVE.fetch_add(bytes, Ordering::SeqCst) + bytes;
    PEAK.fetch_max(live, Ordering::SeqCst);
    CALLS.fetch_add(1, Ordering::SeqCst);
}

unsafe impl GlobalAlloc for Tracking {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            added(layout.size());
        }
        pointer
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc_zeroed(layout) };
        if !pointer.is_null() {
            added(layout.size());
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::SeqCst);
        unsafe { System.dealloc(pointer, layout) };
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, bytes: usize) -> *mut u8 {
        let replacement = unsafe { System.realloc(pointer, layout, bytes) };
        if !replacement.is_null() {
            LIVE.fetch_sub(layout.size(), Ordering::SeqCst);
            added(bytes);
        }
        replacement
    }
}

#[global_allocator]
static ALLOCATOR: Tracking = Tracking;

fn main() {
    let base_only = std::env::args().nth(1).is_some_and(|value| value == "base");
    let cold_baseline = LIVE.load(Ordering::SeqCst);
    #[cfg(scheme_std)]
    drop(parrot_scheme_rust::ThreadInterrupt::current());
    let baseline = LIVE.load(Ordering::SeqCst);
    let thread_live = baseline - cold_baseline;
    PEAK.store(baseline, Ordering::SeqCst);
    CALLS.store(0, Ordering::SeqCst);
    let mut vm = if base_only {
        Vm::with_libraries(Default::default(), parrot_scheme_rust::LibrarySet::only(&[]).unwrap()).unwrap()
    } else { Vm::default() };
    let startup_live = LIVE.load(Ordering::SeqCst) - baseline;
    let startup_peak = PEAK.load(Ordering::SeqCst) - baseline;
    let startup_calls = CALLS.load(Ordering::SeqCst);
    {
        let result = vm.eval("(+ 19 23)").unwrap();
        assert_eq!(result.values, ["42"]);
    }
    vm.try_collect_garbage().unwrap();
    let evaluated_live = LIVE.load(Ordering::SeqCst) - baseline;
    let evaluated_peak = PEAK.load(Ordering::SeqCst) - baseline;
    let evaluated_calls = CALLS.load(Ordering::SeqCst);
    drop(vm);
    let dropped_live = LIVE.load(Ordering::SeqCst) - baseline;
    assert_eq!(dropped_live, 0, "VM teardown retained allocator requests");
    println!(
        "memory\t{thread_live}\t{startup_live}\t{startup_peak}\t{startup_calls}\t{evaluated_live}\t{evaluated_peak}\t{evaluated_calls}\t{dropped_live}"
    );
}
