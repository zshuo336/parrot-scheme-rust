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
    if matches!(
        operation.as_str(),
        "floor" | "ceiling" | "truncate" | "round"
    ) {
        vm.eval(
            "(define magnitude (* scale scale))
        (define oddq (+ scale 1)) (define upper (+ scale 2))
        (define wide-tie (/ (+ (* 2 oddq) 1) 2))
        (define wide-neg (- wide-tie)) (define neg-upper (- upper))
        (define below (/ (+ (* magnitude d) p) d))
        (define neg-below (- below)) (define next (+ magnitude 1))
        (define neg-next (- next)) (define neg-mag (- magnitude))",
        )
        .unwrap();
    }
    if input == "deep" {
        vm.eval(
            "(define tall (expt 2 4096)) (define high (+ tall 2))
                 (define deep (/ (- (* tall high) 1) tall))",
        )
        .unwrap();
    }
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
    let mut observed = Window {
        ordinal,
        persistent: mode == "persistent",
        ..Window::default()
    };
    let mut slices = 0;
    let outcome = loop {
        WINDOW.set(Some(observed));
        let step = vm.run_slice(1);
        observed = WINDOW.replace(None).unwrap();
        slices += 1;
        if step.is_err() || vm.debug_event().operation != event {
            break step;
        }
        assert!(matches!(step.unwrap(), RunState::Yielded));
        assert!(slices < 10000);
    };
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
    println!("{} {} {}", observed.calls, observed.refusals, slices);
}
