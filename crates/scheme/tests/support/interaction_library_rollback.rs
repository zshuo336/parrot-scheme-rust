use parrot_scheme_rust::{Engine, EngineConfig, Interaction};

fn expect_value(session: &Interaction, source: &str, expected: &str) {
    let evaluation = session.evaluate("interaction.ss", source).unwrap();
    assert_eq!(evaluation.values, [expected], "{source}");
}

fn expect_error(session: &Interaction, source: &str) {
    assert!(
        session.evaluate("interaction.ss", source).is_err(),
        "{source}"
    );
}

#[test]
fn rejected_submission_releases_new_declarations_and_their_cached_imports() {
    let bridge = "(library (bridge) (export price) (import (prices)))";
    let prices = "(library (prices) (export price) (import (rnrs)) (define price 1))";
    let mut engine = Engine::new(EngineConfig {
        library_sources: vec![bridge.into()],
        ..Default::default()
    });
    let session = engine.interaction().unwrap();
    expect_error(&session, &format!("{prices}(import (bridge)) (if #t)"));
    expect_error(&session, "(import (bridge)) price");
    expect_error(&session, "(import (prices)) price");
    let replacement = prices.replace("price 1", "price 42");
    expect_value(
        &session,
        &format!("{replacement}(import (bridge)) price"),
        "42",
    );
    expect_error(&session, prices);
    expect_value(&session, "(import (prices)) price", "42");
}

#[test]
fn rejected_declaration_batch_preserves_previously_loaded_version_and_live_state() {
    let first = "(library (counter (1)) (export next) (import (rnrs))
                 (define n 0) (define (next) (set! n (+ 1 n)) n))";
    let newer = "(library (counter (2)) (export next) (import (rnrs)) (define (next) 42))";
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    expect_value(&session, &format!("{first}(import (counter)) (next)"), "1");
    expect_error(&session, &format!("{newer}{first}"));
    expect_value(&session, "(import (counter)) (next)", "2");
    expect_value(
        &session,
        &format!("{newer}(import (prefix (counter (2)) new:)) (new:next)"),
        "42",
    );
}

#[test]
fn preflight_rejects_new_libraries_after_an_earlier_initializer_failed() {
    let bad = "(library (bad) (export) (import (rnrs)) (assert #f))";
    let fresh = "(library (fresh) (export answer) (import (rnrs)) (define answer 42))";
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    expect_error(&session, &format!("{bad}(import (bad))"));
    expect_error(&session, &format!("{fresh}(import (fresh) (bad)) answer"));
    expect_error(&session, "(import (fresh)) answer");
    expect_value(&session, &format!("{fresh}(import (fresh)) answer"), "42");
    expect_error(&session, bad);
}

#[test]
fn transitive_failed_import_rejects_the_whole_submission() {
    let bad = "(library (bad) (export) (import (rnrs)) (assert #f))";
    let bridge = "(library (bridge) (export) (import (bad)))";
    let fresh = "(library (fresh) (export answer) (import (rnrs)) (define answer 42))";
    for cache_imports in [false, true] {
        let mut engine = Engine::default();
        let session = engine.interaction().unwrap();
        let mut setup = format!("{bad}{bridge}");
        if cache_imports {
            setup.push_str("(import (for (bridge) expand))");
        }
        expect_value(&session, &format!("{setup} 1"), "1");
        expect_error(&session, "(import (bad))");
        expect_error(
            &session,
            &format!("{fresh}(import (fresh) (bridge)) answer"),
        );
        expect_error(&session, "(import (fresh)) answer");
        expect_value(&session, &format!("{fresh}(import (fresh)) answer"), "42");
    }
}
