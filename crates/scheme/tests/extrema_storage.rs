use parrot_scheme_rust::{RunState, Vm};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static REQUESTS: Cell<Option<usize>> = const { Cell::new(None) };
}
struct Observer;

fn observe(size: usize) {
    // A 16385-bit magnitude occupies 2049 bytes rounded up to a whole BigUint limb.
    if (2049..=2064).contains(&size) {
        REQUESTS.with(|count| count.set(count.get().map(|n| n + 1)));
    }
}

unsafe impl GlobalAlloc for Observer {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        observe(layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        observe(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, bytes: usize) -> *mut u8 {
        observe(bytes);
        unsafe { System.realloc(pointer, layout, bytes) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Observer = Observer;

fn check_unary(name: &str) {
    let mut vm = Vm::default();
    vm.eval("(define operand (expt 2 16384)) (define selected #f)")
        .unwrap();
    vm.start(&format!("(set! selected ({name} operand)) #t"))
        .unwrap();
    REQUESTS.with(|count| count.set(Some(0)));
    let evaluation = loop {
        match vm.run_slice(64).unwrap() {
            RunState::Complete(out) => break out,
            RunState::Yielded => {}
            #[cfg(feature = "std")]
            RunState::Waiting { .. } => panic!("unexpected wait"),
        }
    };
    let requests = REQUESTS.with(|count| count.replace(None).unwrap());
    println!("{name}: {requests} magnitude-sized allocations");
    assert_eq!(evaluation.values, ["#t"]);
    assert_eq!(vm.eval("(= selected operand)").unwrap().values, ["#t"]);
    assert_eq!(requests, 0, "{name} copied the loaded integer");
}

#[test]
fn unary_min_reuses_the_loaded_big_integer() {
    check_unary("min");
}

#[test]
fn unary_max_reuses_the_loaded_big_integer() {
    check_unary("max");
}
