use crate::{
    ErrorKind, ResourceLimits,
    compiler::Datum,
    resources::ResourceBudget,
    syntax::{Context, Plan, Template, Wrapped},
};
use alloc::boxed::Box;
use triomphe::Arc;

#[test]
fn captured_imports_keep_their_original_bindings_after_shadowing_and_reimport() {
    use crate::compiler::ResolvedBinding;
    use crate::libraries::{Binding, Imports};

    let mut imports = Arc::new(Imports::new());
    for (local, canonical, syntax) in [
        ("plus", "+", false),
        ("choice", "if", true),
        ("user", "\0library:3:x", false),
        ("macro", "\0macro:7", true),
    ] {
        Arc::make_mut(&mut imports)
            .try_insert(
                local.into(),
                Binding {
                    canonical: canonical.into(),
                    syntax,
                    phases: Default::default(),
                },
            )
            .unwrap();
    }
    let original = Context {
        imports: Some(imports.clone()),
        ..Default::default()
    };
    let mut local = original.clone();
    local
        .bindings
        .insert("plus".into(), ResolvedBinding::Runtime("slot".into()));
    *Arc::make_mut(&mut imports) = Imports::new();
    assert_eq!(original.binding("plus"), ResolvedBinding::Standard("+"));
    assert_eq!(local.binding("plus"), ResolvedBinding::Runtime("slot"));
    assert_eq!(original.binding("choice"), ResolvedBinding::Syntax("if"));
    assert_eq!(
        original.binding("user"),
        ResolvedBinding::Runtime("\0library:3:x")
    );
    assert_eq!(original.binding("macro"), ResolvedBinding::Macro(7));
    assert_eq!(
        original.binding("missing"),
        ResolvedBinding::Unbound("missing")
    );
}

#[test]
fn lexical_and_imported_scope_copies_reserve_before_cloning() {
    for imported in [false, true] {
        let mut context = Context::default();
        for i in 0..100000 {
            let name = alloc::format!("entry-{i}");
            if imported {
                context.bindings.insert(
                    name,
                    crate::compiler::IdentifierBinding::Standard("+".into()),
                );
            } else {
                context.local_slots.insert(name);
            }
        }
        let small = ResourceBudget::new(ResourceLimits {
            allocation_bytes: 1000,
            source_bytes: 0,
            snapshot_bytes: 0,
            ..Default::default()
        })
        .unwrap();
        let before = small.usage();
        let error = context.reserve_copy(Some(&small)).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Resource);
        assert!(error.message.contains("Allocation"));
        assert_eq!(small.usage(), before);
        assert_eq!(context.bindings.len() + context.local_slots.len(), 100000);
    }
}

#[test]
fn rejected_scope_copy_leaves_the_cumulative_ledger_unchanged() {
    let mut context = Context::default();
    context.local_slots.insert("x".repeat(8192));
    for (allocation_bytes, work_units) in [(512, 32), (16384, 1)] {
        let budget = ResourceBudget::new(ResourceLimits {
            allocation_bytes,
            work_units,
            source_bytes: 0,
            snapshot_bytes: 0,
        })
        .unwrap();
        budget.work(1).unwrap();
        let before = budget.usage();
        assert_eq!(
            context.reserve_copy(Some(&budget)).unwrap_err().kind,
            ErrorKind::Resource
        );
        assert_eq!(before, budget.usage());
    }
}

#[test]
fn cloned_syntax_objects_share_one_budgeted_immutable_context() {
    let budget = ResourceBudget::new(ResourceLimits {
        source_bytes: 0,
        snapshot_bytes: 0,
        ..Default::default()
    })
    .unwrap();
    let mut context = Context::default();
    for i in 0..400 {
        context.local_slots.insert(alloc::format!("slot-{i}"));
    }
    let wrapped = Wrapped {
        datum: Datum::Symbol("x".into(), None).into(),
        context: context.shared(Some(&budget)).unwrap(),
    };
    let initial = budget.usage();
    assert!(initial.allocation_bytes > 400 * 48);
    for _ in 0..3000 {
        let cloned = wrapped.clone();
        assert!(triomphe::Arc::ptr_eq(&cloned.context, &wrapped.context));
        assert!(cloned.bytes() < 1024);
    }
    assert_eq!(initial, budget.usage());
}

#[test]
fn epoch_relocation_reserves_copy_before_mutating_shared_context() {
    let original = Context::default().shared(None).unwrap();
    let mut plan = Plan::Template(Template::Constant(Box::new(Wrapped {
        datum: Datum::Symbol("x".into(), None).into(),
        context: original.clone(),
    })));
    let small = ResourceBudget::new(ResourceLimits {
        allocation_bytes: 1,
        source_bytes: 0,
        snapshot_bytes: 0,
        ..Default::default()
    })
    .unwrap();
    assert_eq!(
        plan.stamp(10, Some(&small)).unwrap_err().kind,
        ErrorKind::Resource
    );
    assert_eq!(original.epoch, 0);
    assert_eq!(small.usage().allocation_bytes, 0);
    plan.stamp(10, None).unwrap();
    let Plan::Template(Template::Constant(wrapped)) = plan else {
        unreachable!()
    };
    assert_eq!(wrapped.context.epoch, 11);
    assert_eq!(original.epoch, 0);
    assert!(!triomphe::Arc::ptr_eq(&wrapped.context, &original));
}
