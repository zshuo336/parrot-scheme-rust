use parrot_scheme_rust::{RunState, Vm};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

const TEXT_LEN: usize = 16_381;
thread_local! {
    static COPIES: Cell<Option<usize>> = const { Cell::new(None) };
}

struct Observed;

fn observe(size: usize, alignment: usize) {
    if size == TEXT_LEN && alignment == 1 {
        COPIES.with(|count| count.set(count.get().map(|n| n + 1)));
    }
}

unsafe impl GlobalAlloc for Observed {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        observe(layout.size(), layout.align());
        unsafe { System.alloc(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        observe(size, layout.align());
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Observed = Observed;

#[test]
fn fetching_literals_and_case_clauses_does_not_copy_their_source_text() {
    let text = "x".repeat(TEXT_LEN);
    let cases = [
        (format!("(string-length \"{text}\")"), TEXT_LEN.to_string()),
        (
            format!("(case #t ((#t \"{text}\") 42) (else 0))"),
            "42".into(),
        ),
    ];
    let mut copies = Vec::new();
    for (source, expected) in cases {
        let mut vm = Vm::default();
        vm.start(&source).unwrap();
        COPIES.with(|count| count.set(Some(0)));
        let result = loop {
            match vm.run_slice(32).unwrap() {
                RunState::Complete(result) => break result,
                RunState::Yielded => {}
                #[cfg(feature = "std")]
                RunState::Waiting { .. } => panic!("unexpected host suspension"),
            }
        };
        copies.push(COPIES.with(|count| count.replace(None).unwrap()));
        assert_eq!(result.values, [expected]);
    }
    assert_eq!(copies, [0, 0], "text copies after compilation");
}

#[test]
fn updating_an_existing_binding_reuses_its_stored_name() {
    let name = "v".repeat(TEXT_LEN);
    let mut vm = Vm::default();
    vm.start(&format!(
        "(define {name} #f) (set! {name} #t) (set! {name} #f) {name}"
    ))
    .unwrap();
    COPIES.with(|count| count.set(Some(0)));
    let result = loop {
        match vm.run_slice(32).unwrap() {
            RunState::Complete(result) => break result,
            RunState::Yielded => {}
            #[cfg(feature = "std")]
            RunState::Waiting { .. } => panic!("unexpected host suspension"),
        }
    };
    assert_eq!(COPIES.with(|count| count.replace(None)), Some(1));
    assert_eq!(result.values, ["#f"]);
}
