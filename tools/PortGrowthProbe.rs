use parrot_scheme_rust::{ErrorKind, Vm};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

struct Allocator;
static OBSERVE: AtomicBool = AtomicBool::new(false);
static REJECT: AtomicBool = AtomicBool::new(false);
static MATCHES: AtomicUsize = AtomicUsize::new(0);
static DENIED: AtomicUsize = AtomicUsize::new(0);
static PERSIST: AtomicBool = AtomicBool::new(false);

fn reject(bytes: usize) -> bool {
    if OBSERVE.load(Ordering::SeqCst) && PERSIST.load(Ordering::SeqCst)
        && DENIED.load(Ordering::SeqCst) != 0 {
        DENIED.fetch_add(1, Ordering::SeqCst);
        return true;
    }
    if OBSERVE.load(Ordering::SeqCst) && bytes == 4 * 1_048_576 {
        MATCHES.fetch_add(1, Ordering::SeqCst);
        if REJECT.swap(false, Ordering::SeqCst) {
            DENIED.fetch_add(1, Ordering::SeqCst);
            return true;
        }
    }
    false
}

unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if reject(layout.size()) {
            std::ptr::null_mut()
        } else {
            unsafe { System.alloc(layout) }
        }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, bytes: usize) -> *mut u8 {
        if reject(bytes) {
            std::ptr::null_mut()
        } else {
            unsafe { System.realloc(pointer, layout, bytes) }
        }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) };
    }
}

#[global_allocator]
static ALLOCATOR: Allocator = Allocator;

fn main() {
    let mode = std::env::args().nth(1).unwrap();
    let persistent = mode == "persistent";
    let fail = mode == "reject" || persistent;
    PERSIST.store(persistent, Ordering::SeqCst);
    let mut vm = Vm::default();
    vm.eval("(define storage (call-with-values open-string-output-port list)) (define p (car storage)) (define get (cadr storage)) (define chunk (make-string 524288 #\\a)) (put-string p chunk)").unwrap();
    REJECT.store(fail, Ordering::SeqCst);
    OBSERVE.store(true, Ordering::SeqCst);
    let result = vm.eval("(put-string p chunk 0 524287)");
    OBSERVE.store(false, Ordering::SeqCst);
    REJECT.store(false, Ordering::SeqCst);
    let matches = MATCHES.load(Ordering::SeqCst);
    let denied = DENIED.load(Ordering::SeqCst);
    assert!(
        matches > 0,
        "probe did not observe the bounded growth allocation"
    );
    if fail {
        let error = result.unwrap_err();
        assert_eq!(error.kind, ErrorKind::Resource);
        if persistent {
            assert!(denied >= 2 && error.message.is_empty());
        } else {
            assert_eq!(denied, 1);
            assert_eq!(error.message, "Port buffer allocation failed");
        }
        assert_eq!(
            vm.eval(
                "(let ((s (get))) (list (string-length s) (char->integer (string-ref s 524287))))"
            )
            .unwrap()
            .values,
            ["(524288 97)"]
        );
    } else {
        assert_eq!(denied, 0);
        result.unwrap();
        assert_eq!(
            vm.eval("(string-length (get))").unwrap().values,
            ["1048575"]
        );
    }
    vm.try_collect_garbage().unwrap();
    assert_eq!(vm.eval("(+ 19 23)").unwrap().values, ["42"]);
    println!("growth\t{matches}\t{denied}\ttrue");
}
