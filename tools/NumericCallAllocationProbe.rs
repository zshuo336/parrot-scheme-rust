use parrot_scheme_rust::{ErrorKind, RunState, Vm};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

#[derive(Clone, Copy, Default)]
struct Window {
    ordinal: usize,
    persistent: bool,
    calls: usize,
    refusals: usize,
}

thread_local! { static WINDOW: Cell<Option<Window>> = const { Cell::new(None) }; }

fn refuse() -> bool {
    WINDOW.with(|slot| {
        let Some(mut window) = slot.get() else {
            return false;
        };
        window.calls += 1;
        let deny = window.calls == window.ordinal || (window.persistent && window.refusals > 0);
        window.refusals += usize::from(deny);
        slot.set(Some(window));
        deny
    })
}

struct Injected;
#[global_allocator]
static ALLOCATOR: Injected = Injected;

unsafe impl GlobalAlloc for Injected {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if refuse() {
            return std::ptr::null_mut();
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if refuse() {
            return std::ptr::null_mut();
        }
        unsafe { System.realloc(ptr, layout, size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [operation, input, expected, ordinal, mode] = args.as_slice() else {
        panic!("expected operation, input binding, expected value, allocation ordinal and mode");
    };
    let ordinal = ordinal.parse::<usize>().unwrap();
    let mut vm = Vm::default();
    vm.eval(
        "
        (define saved 'old) (define scale (expt 2 700))
        (define p (- scale 1)) (define d (+ scale 1))
        (define ne (- scale)) (define q (/ p d))
        (define fraction -1.25) (define tiny 5e-324)
        (define maximum 1.7976931348623157e308)
        (define last -9007199254740991.0)
    ",
    )
    .unwrap();
    let expression = format!("(set! saved ({operation} {input}))");
    let event = format!("CALL {operation}");
    vm.start(&expression).unwrap();
    for _ in 0..64 {
        if vm.debug_event().operation == event {
            break;
        }
        assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
    }
    assert_eq!(vm.debug_event().operation, event);
    WINDOW.set(Some(Window {
        ordinal,
        persistent: mode == "persistent",
        ..Window::default()
    }));
    let outcome = vm.run_slice(1);
    let observed = WINDOW.replace(None).unwrap();
    if ordinal == 0 {
        assert_eq!(observed.refusals, 0);
        assert!(matches!(outcome.unwrap(), RunState::Yielded));
        while matches!(vm.run_slice(32).unwrap(), RunState::Yielded) {}
    } else {
        assert!(observed.refusals > 0);
        assert_eq!(outcome.unwrap_err().kind, ErrorKind::Resource);
        vm.try_collect_garbage().unwrap();
        assert_eq!(
            vm.eval("(and (eq? saved 'old) (= p (* d q)))")
                .unwrap()
                .values,
            ["#t"]
        );
        vm.eval(&expression).unwrap();
    }
    assert_eq!(
        vm.eval(&format!("(eqv? saved {expected})")).unwrap().values,
        ["#t"]
    );
    println!("{} {}", observed.calls, observed.refusals);
}
