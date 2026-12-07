//! Run as a separate process with observe, once or persistent.
use parrot_scheme_rust::{ErrorKind, RunState, Vm};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

const OUTPUT_BYTES: usize = 4093 * size_of::<char>();
const OFF: usize = 0;
const OBSERVE: usize = 1;
const ONCE: usize = 2;
const PERSISTENT: usize = 3;
static MODE: AtomicUsize = AtomicUsize::new(OFF);
static MATCHES: AtomicUsize = AtomicUsize::new(0);
static DENIED: AtomicUsize = AtomicUsize::new(0);

struct Probe;
#[global_allocator]
static ALLOCATOR: Probe = Probe;

fn deny(bytes: usize) -> bool {
    let mode = MODE.load(SeqCst);
    if mode == OFF { return false; }
    let targeted = bytes == OUTPUT_BYTES;
    if targeted { MATCHES.fetch_add(1, SeqCst); }
    if (targeted && mode >= ONCE && DENIED.load(SeqCst) == 0)
        || (mode == PERSISTENT && DENIED.load(SeqCst) > 0)
    {
        DENIED.fetch_add(1, SeqCst);
        return true;
    }
    false
}

unsafe impl GlobalAlloc for Probe {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if deny(layout.size()) { std::ptr::null_mut() } else { unsafe { System.alloc(layout) } }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if deny(size) { std::ptr::null_mut() } else { unsafe { System.realloc(ptr, layout, size) } }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

fn main() {
    let mode = match std::env::args().nth(1).as_deref() {
        Some("observe") => OBSERVE, Some("once") => ONCE, Some("persistent") => PERSISTENT,
        _ => panic!("expected observe, once or persistent"),
    };
    let mut vm = Vm::default();
    vm.eval(r#"(define a (make-string 4000 #\a)) (define b (make-string 93 #\b)) (define result 'old)"#).unwrap();
    vm.start("(set! result (string-append a b))").unwrap();
    MODE.store(mode, SeqCst);
    let result = loop {
        match vm.run_slice(1) {
            Ok(RunState::Yielded) => {}
            end => break end,
        }
    };
    MODE.store(OFF, SeqCst);
    let matches = MATCHES.load(SeqCst);
    let denied = DENIED.load(SeqCst);
    assert_eq!(matches, 1);
    if mode == OBSERVE {
        assert!(matches!(result, Ok(RunState::Complete(_))));
        assert_eq!(denied, 0);
    } else {
        let error = result.unwrap_err();
        assert_eq!(error.kind, ErrorKind::Resource);
        if mode == ONCE {
            assert_eq!(denied, 1);
            assert_eq!(error.message, "Sequence buffer allocation failed");
        } else {
            assert!(denied >= 2 && error.message.is_empty());
        }
        vm.try_collect_garbage().unwrap();
        assert_eq!(vm.eval("(list result (string-length a) (string-length b))").unwrap().values, ["(old 4000 93)"]);
        vm.eval("(set! result (string-append a b))").unwrap();
    }
    assert_eq!(vm.eval("(list (string-length result) (char->integer (string-ref result 3999)) (char->integer (string-ref result 4000)))").unwrap().values, ["(4093 97 98)"]);
    println!("append\t{matches}\t{denied}\ttrue");
}
