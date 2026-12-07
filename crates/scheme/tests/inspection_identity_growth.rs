extern crate alloc;

#[path = "../src/inspection_identities.rs"]
mod inspection_identities;

use inspection_identities::Identities;
use parrot_scheme_rust::{Cancellation, CompilationInspector, ErrorKind, Limits};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct TestAllocator;
thread_local! {
    static REFUSE: Cell<bool> = const { Cell::new(false) };
    static REJECTIONS: Cell<usize> = const { Cell::new(0) };
    static LAST: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
    static DENY_ONCE: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}

fn refuse(layout: Layout) -> bool {
    let request = (layout.size(), layout.align());
    if REFUSE.try_with(Cell::get).unwrap_or(false)
        || DENY_ONCE
            .try_with(|target| target.get() == request)
            .unwrap_or(false)
    {
        DENY_ONCE.with(|target| target.set((0, 0)));
        LAST.with(|last| last.set(request));
        REJECTIONS.with(|count| count.set(count.get() + 1));
        return true;
    }
    false
}

unsafe impl GlobalAlloc for TestAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if refuse(layout) {
            std::ptr::null_mut()
        } else {
            unsafe { System.alloc(layout) }
        }
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        unsafe { System.dealloc(p, layout) }
    }
}

#[test]
fn public_inspector_returns_resource_on_identity_growth_and_can_retry() {
    let mut table = Identities::default();
    for i in 0..200 {
        REFUSE.with(|flag| flag.set(true));
        let reservation = table.reserve_one();
        REFUSE.with(|flag| flag.set(false));
        if reservation.is_err() {
            table.reserve_one().unwrap();
        }
        table.insert_reserved(i, i.to_string());
    }
    let target = LAST.with(Cell::get);
    assert!(target.0 > 4096);
    let names = (0..240)
        .map(|i| format!("item{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let source = format!("(define-syntax m (syntax-rules () ((_ x) (quote x)))) (m #({names}))");
    let inspect = || {
        CompilationInspector::inspect(
            "growth.ss",
            &source,
            &Default::default(),
            Limits::default(),
            Cancellation::default(),
        )
    };
    let before = inspect().unwrap();
    DENY_ONCE.with(|slot| slot.set(target));
    let result = inspect();
    let remaining = DENY_ONCE.with(|slot| slot.replace((0, 0)));
    assert_eq!(remaining, (0, 0));
    let error = result.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Resource);
    assert_eq!(error.message, "Inspection identity table allocation failed");
    let after = inspect().unwrap();
    assert_eq!(after.steps()[0].output, before.steps()[0].output);
    let identities = |trace: &parrot_scheme_rust::Inspection| {
        trace.steps()[0]
            .identifiers()
            .iter()
            .map(|id| (id.name.clone(), id.reference_identity, id.binding_identity))
            .collect::<Vec<_>>()
    };
    assert_eq!(identities(&after), identities(&before));
}
#[global_allocator]
static ALLOCATOR: TestAllocator = TestAllocator;

#[test]
fn identity_table_retries_real_growth_without_losing_ids_or_collision_keys() {
    let mut table = Identities::default();
    let mut growths = 0;
    let keys: Vec<_> = (0..257).map(|i| format!("binding-{i}")).collect();
    // Repeated hashes exercise key equality during lookup and after a rehash.
    for (index, key) in keys.iter().enumerate() {
        let hash = (index % 17) as u64;
        REJECTIONS.with(|count| count.set(0));
        REFUSE.with(|flag| flag.set(true));
        let reservation = table.reserve_one();
        REFUSE.with(|flag| flag.set(false));
        let rejected = REJECTIONS.with(Cell::get);
        if reservation.is_err() {
            assert_eq!(rejected, 1);
            assert_eq!(table.len(), index);
            assert_eq!(table.find(hash, key), None);
            for (i, old) in keys[..index].iter().enumerate() {
                assert_eq!(table.find((i % 17) as u64, old), Some(i + 1));
            }
            growths += 1;
            table.reserve_one().unwrap();
        } else {
            assert_eq!(rejected, 0);
        }
        let owned = key.clone();
        REFUSE.with(|flag| flag.set(true));
        let id = table.insert_reserved(hash, owned);
        let found = table.find(hash, key);
        REFUSE.with(|flag| flag.set(false));
        assert_eq!(id, index + 1);
        assert_eq!(found, Some(id));
        assert_eq!(REJECTIONS.with(Cell::get), rejected);
    }
    assert!(growths >= 3);
    println!(
        "verified {} keys, {growths} allocator refusals and retries",
        keys.len()
    );
}
