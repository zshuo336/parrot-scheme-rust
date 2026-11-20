// 由 tools/migrate_java_tests.py 从冻结 Java AST 生成。不得手工删除失败用例。
use parrot_scheme_rust::{Datum, Limits, Vm, read};
fn observe(program: &str, part: &str) -> String {
    if part == "write" {
        return program.to_string();
    }
    let mut forms = read(program, &Limits::default()).unwrap();
    let last = forms.pop().unwrap();
    let expr = if part == "components" {
        Datum::list(vec![
            Datum::symbol("let"),
            Datum::list(vec![Datum::list(vec![
                Datum::symbol("numeric-result"),
                last,
            ])]),
            Datum::list(vec![
                Datum::symbol("list"),
                Datum::list(vec![
                    Datum::symbol("real-part"),
                    Datum::symbol("numeric-result"),
                ]),
                Datum::list(vec![
                    Datum::symbol("imag-part"),
                    Datum::symbol("numeric-result"),
                ]),
            ]),
        ])
    } else {
        Datum::list(vec![Datum::symbol(part), last])
    };
    forms.push(expr);
    forms.iter().map(Datum::write).collect::<Vec<_>>().join(" ")
}
fn floating(s: &str) -> f64 {
    match s {
        "+inf.0" | "Infinity" => f64::INFINITY,
        "-inf.0" | "-Infinity" => f64::NEG_INFINITY,
        "+nan.0" | "NaN" => f64::NAN,
        _ => s.parse().unwrap(),
    }
}
fn near(id: &str, actual: f64, expected: f64, tolerance: &str) {
    if tolerance == "relative" {
        if expected == 0.0 || !expected.is_finite() {
            assert!(
                actual.to_bits() == expected.to_bits() || actual.is_nan() && expected.is_nan(),
                "{id}: {actual} != {expected}"
            );
        } else {
            assert!(
                (actual / expected - 1.0).abs() <= 4e-13,
                "{id}: {actual} != {expected}"
            );
        }
    } else {
        let n = expected.abs();
        let ulp = if n == 0.0 {
            f64::from_bits(1)
        } else {
            let exponent = ((n.to_bits() >> 52) & 2047) as i32;
            if exponent > 52 {
                f64::from_bits(((exponent - 52) as u64) << 52)
            } else {
                f64::from_bits(1u64 << (exponent.max(1) - 1))
            }
        };
        let times = if tolerance == "ulp3" { 3.0 } else { 2.0 };
        assert!(
            actual == expected
                || actual.is_nan() && expected.is_nan()
                || (actual - expected).abs() <= ulp * times,
            "{id}: {actual} != {expected} within {times} ULP"
        );
    }
}
fn check(id: &str, program: &str, mode: &str, expected: &str) {
    if mode.starts_with("float:") || mode.starts_with("components:") {
        let parts = mode.split(':').collect::<Vec<_>>();
        let components = parts[0] == "components";
        let result = Vm::default()
            .eval(&observe(
                program,
                if components { "components" } else { parts[1] },
            ))
            .expect(id);
        let actual = &result.values[0];
        let actual = actual
            .trim_matches(['(', ')'])
            .split_whitespace()
            .map(floating)
            .collect::<Vec<_>>();
        let expected = expected.split(',').map(floating).collect::<Vec<_>>();
        assert_eq!(actual.len(), expected.len(), "{id}");
        for (a, e) in actual.into_iter().zip(expected) {
            near(id, a, e, parts.last().unwrap());
        }
        return;
    }
    let result = Vm::default().eval(program);
    match mode {
        "error" => assert_eq!(
            result.expect_err(id).kind.code(),
            expected,
            "{id}: {program}"
        ),
        "error_any" => {
            result.expect_err(id);
        }
        "value_count" => assert_eq!(
            result.expect(id).values.len().to_string(),
            expected,
            "{id}: {program}"
        ),
        "write" => {
            let result = result.expect(id);
            let actual = result
                .values
                .last()
                .map(String::as_str)
                .unwrap_or("#<unspecified>");
            assert_eq!(actual, expected, "{id}: {program}");
        }
        _ => panic!("Unknown migrated test mode: {mode}"),
    }
}

#[test]
fn java_0000_basenumericcontracttest_numerictowerpredicatesdistinguishrealobjectsfromzeroimaginaryvalues_1()
 {
    check(
        "BaseNumericContractTest#numericTowerPredicatesDistinguishRealObjectsFromZeroImaginaryValues/1",
        "(import (rnrs)) (define (classify n) (append (map (lambda (p) (p n)) (list number? complex? real? rational? integer? real-valued? rational-valued? integer-valued?)) (if (number? n) (list (exact? n) (inexact? n)) '()))) (map classify (list 3 1/2 3.0 +inf.0 3.0+0.0i 1+2i 'symbol))",
        "write",
        "((#t #t #t #t #t #t #t #t #t #f) (#t #t #t #t #f #t #t #f #t #f) (#t #t #t #t #t #t #t #t #f #t) (#t #t #t #f #f #t #f #f #f #t) (#t #t #f #f #f #t #t #t #f #t) (#t #t #f #f #f #f #f #f #t #f) (#f #f #f #f #f #f #f #f))",
    );
}
#[test]
fn java_0001_basenumericcontracttest_comparisonskeepexactorderingnansandvalidateafteranearlyfalse_1()
 {
    check(
        "BaseNumericContractTest#comparisonsKeepExactOrderingNaNsAndValidateAfterAnEarlyFalse/1",
        "(import (rnrs)) (define huge (expt 10 1000)) (define tiny (/ 1 huge)) (list (= 9007199254740993 9007199254740992.0) (> 9007199254740993 9007199254740992.0) (> huge 1e300) (> tiny 0.0) (< (- tiny) -0.0) (= 1+2i 1.0+2.0i) (= 3 3.0+0.0i) (= +nan.0 +nan.0) (< +nan.0 1) (> +nan.0 1) (<= 1 +nan.0) (>= 1 +nan.0))",
        "write",
        "(#f #t #t #t #t #t #t #f #f #f #f #f)",
    );
}
#[test]
fn java_0002_basenumericcontracttest_signsparityextremaandabsolutevalueskeepexactnessandfiniteclassification_1()
 {
    check(
        "BaseNumericContractTest#signsParityExtremaAndAbsoluteValuesKeepExactnessAndFiniteClassification/1",
        "(import (rnrs)) (define h (expt 10 1000)) (list (finite? h) (infinite? h) (positive? (/ 1 h)) (negative? (/ -1 h)) (zero? (/ 1 h)) (zero? 0.0-0.0i) (positive? -0.0) (odd? -3.0) (even? -3) (even? h) (odd? (+ h 1)) (min 1/3 1/2) (max 4 3.0) (abs -3/2) (abs -inf.0))",
        "write",
        "(#t #f #t #t #f #t #f #t #f #t #t 1/3 4.0 3/2 +inf.0)",
    );
}
#[test]
fn java_0003_basenumericcontracttest_signsparityextremaandabsolutevalueskeepexactnessandfiniteclassification_2()
 {
    check(
        "BaseNumericContractTest#signsParityExtremaAndAbsoluteValuesKeepExactnessAndFiniteClassification/2",
        "(import (rnrs)) (list (nan? (min 1 +nan.0)) (nan? (max 1 +nan.0)) (= (max +inf.0 1) +inf.0) (= (min -inf.0 1) -inf.0))",
        "write",
        "(#t #t #t #t)",
    );
}
#[test]
fn java_0004_basenumericcontracttest_exactarithmeticmatchesindependentreducedfractionequations_4() {
    check(
        "BaseNumericContractTest#exactArithmeticMatchesIndependentReducedFractionEquations/4",
        "(import (rnrs)) (list (+) (*) (- 3) (/ 3) (- 1 2 3) (/ 1 2 3))",
        "write",
        "(0 1 -3 1/3 -4 1/6)",
    );
}
#[test]
fn java_0005_basenumericcontracttest_conversionsandrationalpartspreserveexactbinaryvaluesandcomplexcomponents_1()
 {
    check(
        "BaseNumericContractTest#conversionsAndRationalPartsPreserveExactBinaryValuesAndComplexComponents/1",
        "(import (rnrs)) (list (exact 0.1) (exact 0.125) (exact 0.5+0.25i) (inexact 1/2+1/4i) (exact -0.0) (numerator 6/4) (denominator 6/4) (numerator 0.75) (denominator 0.75) (numerator 0) (denominator 0))",
        "write",
        "(3602879701896397/36028797018963968 1/8 1/2+1/4i 0.5+0.25i 0 3 2 3.0 4.0 0 1)",
    );
}
#[test]
fn java_0006_basenumericcontracttest_conversionsandrationalpartspreserveexactbinaryvaluesandcomplexcomponents_3()
 {
    check(
        "BaseNumericContractTest#conversionsAndRationalPartsPreserveExactBinaryValuesAndComplexComponents/3",
        "(import (rnrs)) (define tiny (inexact (/ 1 (expt 2 1074)))) (list (= (exact tiny) (/ 1 (expt 2 1074))) (= (inexact (exact tiny)) tiny))",
        "write",
        "(#t #t)",
    );
}
#[test]
fn java_0007_basenumericcontracttest_euclideanandbalancedrationaldivisionmatchindependentintervalmodels_10()
 {
    check(
        "BaseNumericContractTest#euclideanAndBalancedRationalDivisionMatchIndependentIntervalModels/10",
        "(import (rnrs)) (list (call-with-values (lambda () (div-and-mod 13/2 3/2)) list) (call-with-values (lambda () (div-and-mod 13/2 -3/2)) list) (call-with-values (lambda () (div0-and-mod0 3 2)) list) (call-with-values (lambda () (div-and-mod 6.5 1.5)) list))",
        "write",
        "((4 1/2) (-4 1/2) (2 -1) (4.0 0.5))",
    );
}
#[test]
fn java_0008_basenumericcontracttest_roundingandrationalpartsmatchindependentsmallintegermodels_7()
{
    check(
        "BaseNumericContractTest#roundingAndRationalPartsMatchIndependentSmallIntegerModels/7",
        "(import (rnrs)) (list (floor -1.5) (ceiling -1.5) (truncate -1.5) (round -1.5) (infinite? (floor +inf.0)) (nan? (round +nan.0)))",
        "write",
        "(-2.0 -1.0 -1.0 -2.0 #t #t)",
    );
}
#[test]
fn java_0009_basenumericcontracttest_rationalizeclassifiesoriginalexactobjectsbeforeanybinary64conversion_1()
 {
    check(
        "BaseNumericContractTest#rationalizeClassifiesOriginalExactObjectsBeforeAnyBinary64Conversion/1",
        "(import (rnrs)) (define h (expt 10 1000)) (list (rationalize h +inf.0) (rationalize (- h) -inf.0) (rationalize +inf.0 h) (rationalize -inf.0 (- h)) (nan? (rationalize +inf.0 +inf.0)) (nan? (rationalize -inf.0 -inf.0)) (nan? (rationalize h +nan.0)) (nan? (rationalize +nan.0 h)) (= (rationalize (/ 1 h) 0) (/ 1 h)) (rationalize (/ 1 h) +inf.0))",
        "write",
        "(0.0 0.0 +inf.0 -inf.0 #t #t #t #t #t 0.0)",
    );
}
#[test]
fn java_0010_basenumericcontracttest_gcdandlcmmatchindependenteuclidandpreserveinexactcontagion_5()
{
    check(
        "BaseNumericContractTest#gcdAndLcmMatchIndependentEuclidAndPreserveInexactContagion/5",
        "(import (rnrs)) (list (gcd) (lcm) (gcd 32.0 -36) (lcm 4.0 9) (lcm 0 2.0) (gcd 0 0))",
        "write",
        "(0 1 4.0 36.0 0.0 0)",
    );
}
#[test]
fn java_0011_basenumericcontracttest_powersandintegersquarerootskeepexactresultsandbothreturnvalues_10()
 {
    check(
        "BaseNumericContractTest#powersAndIntegerSquareRootsKeepExactResultsAndBothReturnValues/10",
        "(import (rnrs)) (list (sqrt 0) (expt 0 0) (expt 0.0 0.0) (expt 0 2+i) (expt 0.0 2+i) (sqrt -1))",
        "write",
        "(0 1 1.0 0 0.0 0+1i)",
    );
}
#[test]
fn java_0012_basenumericcontracttest_elementaryfunctionsandcomplexgeometrykeepprincipalbranchesandoptionalshapes_1()
 {
    check(
        "BaseNumericContractTest#elementaryFunctionsAndComplexGeometryKeepPrincipalBranchesAndOptionalShapes/1",
        "(import (rnrs)) (list (= (exp 0) 1) (= (log 1) 0) (= (sin 0) 0) (= (cos 0) 1) (= (tan 0) 0) (= (asin 0) 0) (= (acos 1) 0) (= (atan 0) 0) (= (log 8 2) 3) (< 1.57 (atan 1 0) 1.58) (< 3.14 (imag-part (log -1)) 3.15) (< (imag-part (log -1.0-0.0i)) -3.14) (< (magnitude (- (expt -1 1/2) +i)) 1e-12))",
        "write",
        "(#t #t #t #t #t #t #t #t #t #t #t #t #t)",
    );
}
#[test]
fn java_0013_basenumericcontracttest_elementaryfunctionsandcomplexgeometrykeepprincipalbranchesandoptionalshapes_2()
 {
    check(
        "BaseNumericContractTest#elementaryFunctionsAndComplexGeometryKeepPrincipalBranchesAndOptionalShapes/2",
        "(import (rnrs)) (list (real-part 3+4i) (imag-part 3+4i) (magnitude 3+4i) (magnitude (make-rectangular 7 24)) (< (magnitude (- (make-polar 2 0) 2)) 1e-12) (infinite? (magnitude (make-rectangular +inf.0 +nan.0))) (finite? (expt 10 1000)) (nan? (sin +inf.0)))",
        "write",
        "(3 4 5 25 #t #t #t #t)",
    );
}
#[test]
fn java_0014_bindingcontextidentitytest_lambdafixedrestandcaselambdaformalscaptureequivalentreferences_1()
 {
    check(
        "BindingContextIdentityTest#lambdaFixedRestAndCaseLambdaFormalsCaptureEquivalentReferences/1 [输入 1]",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... ((lambda (p) q) 42)))))))) (build))",
        "write",
        "42",
    );
    check(
        "BindingContextIdentityTest#lambdaFixedRestAndCaseLambdaFormalsCaptureEquivalentReferences/1 [输入 2]",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... ((lambda p (car q)) 42)))))))) (build))",
        "write",
        "42",
    );
    check(
        "BindingContextIdentityTest#lambdaFixedRestAndCaseLambdaFormalsCaptureEquivalentReferences/1 [输入 3]",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... ((lambda (first . p) (car q)) 0 42)))))))) (build))",
        "write",
        "42",
    );
    check(
        "BindingContextIdentityTest#lambdaFixedRestAndCaseLambdaFormalsCaptureEquivalentReferences/1 [输入 4]",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... ((case-lambda ((p) q)) 42)))))))) (build))",
        "write",
        "42",
    );
}
#[test]
fn java_0015_bindingcontextidentitytest_allordinarybindingformsandnamedletusethenewregion_1() {
    check(
        "BindingContextIdentityTest#allOrdinaryBindingFormsAndNamedLetUseTheNewRegion/1 [输入 1]",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let ((p 42)) q)))))))) (build))",
        "write",
        "42",
    );
    check(
        "BindingContextIdentityTest#allOrdinaryBindingFormsAndNamedLetUseTheNewRegion/1 [输入 2]",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let* ((p 42)) q)))))))) (build))",
        "write",
        "42",
    );
    check(
        "BindingContextIdentityTest#allOrdinaryBindingFormsAndNamedLetUseTheNewRegion/1 [输入 3]",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (letrec ((p 42)) q)))))))) (build))",
        "write",
        "42",
    );
    check(
        "BindingContextIdentityTest#allOrdinaryBindingFormsAndNamedLetUseTheNewRegion/1 [输入 4]",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (letrec* ((p 42)) q)))))))) (build))",
        "write",
        "42",
    );
}
#[test]
fn java_0016_bindingcontextidentitytest_allordinarybindingformsandnamedletusethenewregion_2() {
    check(
        "BindingContextIdentityTest#allOrdinaryBindingFormsAndNamedLetUseTheNewRegion/2",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let loop ((p 42)) q)))))))) (build))",
        "write",
        "42",
    );
}
#[test]
fn java_0017_bindingcontextidentitytest_allordinarybindingformsandnamedletusethenewregion_3() {
    check(
        "BindingContextIdentityTest#allOrdinaryBindingFormsAndNamedLetUseTheNewRegion/3",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (do ((p 42)) (#t q))))))))) (build))",
        "write",
        "42",
    );
}
#[test]
fn java_0018_bindingcontextidentitytest_multiplevaluebindingscapturefixedandrestreferences_1() {
    check(
        "BindingContextIdentityTest#multipleValueBindingsCaptureFixedAndRestReferences/1 [输入 1]",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let-values (((p) (values 42))) q)))))))) (build))",
        "write",
        "42",
    );
    check(
        "BindingContextIdentityTest#multipleValueBindingsCaptureFixedAndRestReferences/1 [输入 2]",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let*-values (((p) (values 42))) q)))))))) (build))",
        "write",
        "42",
    );
}
#[test]
fn java_0019_bindingcontextidentitytest_multiplevaluebindingscapturefixedandrestreferences_2() {
    check(
        "BindingContextIdentityTest#multipleValueBindingsCaptureFixedAndRestReferences/2 [输入 1]",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let-values ((p (values 42 43))) q)))))))) (build))",
        "write",
        "(42 43)",
    );
    check(
        "BindingContextIdentityTest#multipleValueBindingsCaptureFixedAndRestReferences/2 [输入 2]",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let*-values ((p (values 42 43))) q)))))))) (build))",
        "write",
        "(42 43)",
    );
}
#[test]
fn java_0020_bindingcontextidentitytest_referencesassignmentandfreeidentityuseoneactualcell_1() {
    check(
        "BindingContextIdentityTest#referencesAssignmentAndFreeIdentityUseOneActualCell/1",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let ((p 40)) (let ((get (lambda () q))) (set! q 42) (list p q (free-identifier=? #'p #'q) (get))))))))))) (build))",
        "write",
        "(42 42 #t 42)",
    );
}
#[test]
fn java_0021_bindingcontextidentitytest_referencesassignmentandfreeidentityuseoneactualcell_2() {
    check(
        "BindingContextIdentityTest#referencesAssignmentAndFreeIdentityUseOneActualCell/2",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let ((p 40)) (let ((outer (lambda () q))) (let ((p 41)) (set! q 42) (list (outer) q))))))))))) (build))",
        "write",
        "(40 42)",
    );
}
#[test]
fn java_0022_bindingcontextidentitytest_internalvariableprocedureandsyntaxdefinitionscaptureequivalentreferences_1()
 {
    check(
        "BindingContextIdentityTest#internalVariableProcedureAndSyntaxDefinitionsCaptureEquivalentReferences/1 [输入 1]",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let () (define p 42) q)))))))) (build))",
        "write",
        "42",
    );
    check(
        "BindingContextIdentityTest#internalVariableProcedureAndSyntaxDefinitionsCaptureEquivalentReferences/1 [输入 2]",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let () (define (p n) (+ n 2)) (q 40))))))))) (build))",
        "write",
        "42",
    );
    check(
        "BindingContextIdentityTest#internalVariableProcedureAndSyntaxDefinitionsCaptureEquivalentReferences/1 [输入 3]",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let () (define-syntax p (identifier-syntax 42)) q)))))))) (build))",
        "write",
        "42",
    );
    check(
        "BindingContextIdentityTest#internalVariableProcedureAndSyntaxDefinitionsCaptureEquivalentReferences/1 [输入 4]",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let ((p 1)) (define p 42) q)))))))) (build))",
        "write",
        "42",
    );
}
#[test]
fn java_0023_bindingcontextidentitytest_toplevelvariableandsyntaxdefinitionsusethewholeprogramregion_1()
 {
    check(
        "BindingContextIdentityTest#topLevelVariableAndSyntaxDefinitionsUseTheWholeProgramRegion/1",
        "(import (rnrs) (rnrs eval)) (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (begin (define p 42) q)))))))) (build)",
        "write",
        "42",
    );
}
#[test]
fn java_0024_bindingcontextidentitytest_toplevelvariableandsyntaxdefinitionsusethewholeprogramregion_2()
 {
    check(
        "BindingContextIdentityTest#topLevelVariableAndSyntaxDefinitionsUseTheWholeProgramRegion/2",
        "(import (rnrs) (rnrs eval)) (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (begin (define-syntax p (identifier-syntax 42)) q)))))))) (build)",
        "write",
        "42",
    );
}
#[test]
fn java_0025_bindingcontextidentitytest_localsyntaxusesboundidentityanddoesnotleaktosiblingforms_1()
{
    check(
        "BindingContextIdentityTest#localSyntaxUsesBoundIdentityAndDoesNotLeakToSiblingForms/1",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (list (let-syntax ((p (identifier-syntax 42))) q) (let-syntax ((q (identifier-syntax 43))) p))))))))) (build))",
        "write",
        "(42 43)",
    );
}
#[test]
fn java_0026_bindingcontextidentitytest_localsyntaxusesboundidentityanddoesnotleaktosiblingforms_2()
{
    check(
        "BindingContextIdentityTest#localSyntaxUsesBoundIdentityAndDoesNotLeakToSiblingForms/2",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (letrec-syntax ((p (syntax-rules () ((_ 0) 42) ((_ n) (q 0))))) (q 1))))))))) (build))",
        "write",
        "42",
    );
}
#[test]
fn java_0027_bindingcontextidentitytest_localsyntaxusesboundidentityanddoesnotleaktosiblingforms_3()
{
    check(
        "BindingContextIdentityTest#localSyntaxUsesBoundIdentityAndDoesNotLeakToSiblingForms/3",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let ((p 7)) (list (let-syntax ((p (identifier-syntax 42))) q) q))))))))) (build))",
        "write",
        "(42 7)",
    );
}
#[test]
fn java_0028_bindingcontextidentitytest_localsyntaxusesboundidentityanddoesnotleaktosiblingforms_4()
{
    check(
        "BindingContextIdentityTest#localSyntaxUsesBoundIdentityAndDoesNotLeakToSiblingForms/4",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let-syntax ((p (identifier-syntax 7))) (let ((q 42)) p))))))))) (build))",
        "write",
        "42",
    );
}
#[test]
fn java_0029_bindingcontextidentitytest_duplicatedeclarationsusenamesandmarksacrossallbindingshapes_2()
 {
    check(
        "BindingContextIdentityTest#duplicateDeclarationsUseNamesAndMarksAcrossAllBindingShapes/2",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let* ((p 1) (q 42)) p)))))))) (build))",
        "write",
        "42",
    );
}
#[test]
fn java_0030_bindingcontextidentitytest_duplicatedeclarationsusenamesandmarksacrossallbindingshapes_3()
 {
    check(
        "BindingContextIdentityTest#duplicateDeclarationsUseNamesAndMarksAcrossAllBindingShapes/3",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let*-values (((p) 1) ((q) 42)) p)))))))) (build))",
        "write",
        "42",
    );
}
#[test]
fn java_0031_bindingcontextidentitytest_differentintroductionmarksretainindependentbindingsandhygiene_1()
 {
    check(
        "BindingContextIdentityTest#differentIntroductionMarksRetainIndependentBindingsAndHygiene/1",
        "(import (rnrs) (rnrs eval)) (let-syntax ((make (syntax-rules () ((_ p) ((lambda (p x) (list p x)) 1 2))))) (make x))",
        "write",
        "(1 2)",
    );
}
#[test]
fn java_0032_bindingcontextidentitytest_differentintroductionmarksretainindependentbindingsandhygiene_2()
 {
    check(
        "BindingContextIdentityTest#differentIntroductionMarksRetainIndependentBindingsAndHygiene/2",
        "(import (rnrs) (rnrs eval)) (let ((x 40)) (let-syntax ((make (syntax-rules () ((_ p) (let ((x 42)) (list p x)))))) (make x)))",
        "write",
        "(40 42)",
    );
}
#[test]
fn java_0033_bindingcontextidentitytest_recordsandenumerationnamesusethesamedefinitionregion_1() {
    check(
        "BindingContextIdentityTest#recordsAndEnumerationNamesUseTheSameDefinitionRegion/1",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let () (define-record-type (p make-p p?) (fields)) (eq? (record-type-descriptor p) (record-type-descriptor q)))))))))) (build))",
        "write",
        "#t",
    );
}
#[test]
fn java_0034_bindingcontextidentitytest_recordsandenumerationnamesusethesamedefinitionregion_2() {
    check(
        "BindingContextIdentityTest#recordsAndEnumerationNamesUseTheSameDefinitionRegion/2",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let () (define-enumeration p (red blue) colors) (q red))))))))) (build))",
        "write",
        "red",
    );
}
#[test]
fn java_0035_bindingcontextidentitytest_librarymacrosandevalkeepbindingmetadataacrossphases_1() {
    check(
        "BindingContextIdentityTest#libraryMacrosAndEvalKeepBindingMetadataAcrossPhases/1",
        "(library (binding maker) (export build run) (import (rnrs)) (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(... (let ((p 42)) q)))))))) (define (run) (build)))\n(import (rnrs) (rnrs eval) (binding maker)) (list (run) (build) (eval '(build) (environment '(rnrs) '(binding maker))))",
        "write",
        "(42 42 42)",
    );
}
#[test]
fn java_0036_bitwisecontracttest_arbitraryprecisionlogicagreeswithindependentbooleantruthtables_5()
{
    check(
        "BitwiseContractTest#arbitraryPrecisionLogicAgreesWithIndependentBooleanTruthTables/5",
        "(import (rnrs) (rnrs eval)) (list (bitwise-and -7) (bitwise-ior -7) (bitwise-xor -7))",
        "write",
        "(-7 -7 -7)",
    );
}
#[test]
fn java_0037_bitwisecontracttest_hugenoopupdatesandemptyfieldsneverallocatetheirindex_1() {
    check(
        "BitwiseContractTest#hugeNoOpUpdatesAndEmptyFieldsNeverAllocateTheirIndex/1",
        "(import (rnrs) (rnrs eval)) (let ((huge (expt 2 4096))) (list (bitwise-copy-bit 42 huge 0) (bitwise-copy-bit -42 huge 1) (bitwise-reverse-bit-field 42 huge huge) (bitwise-copy-bit-field 42 huge huge -1) (bitwise-copy-bit-field -42 huge (+ huge 100) -1) (bitwise-rotate-bit-field 42 huge huge huge)))",
        "write",
        "(42 -42 42 42 -42 42)",
    );
}
#[test]
fn java_0038_bitwisecontracttest_rotationcountsarereducedasexactintegersbeforeresourcechecks_1() {
    check(
        "BitwiseContractTest#rotationCountsAreReducedAsExactIntegersBeforeResourceChecks/1",
        "(import (rnrs) (rnrs eval)) (let ((huge (expt 2 4096))) (list (bitwise-rotate-bit-field 1 0 8 huge) (bitwise-rotate-bit-field 1 0 8 (+ huge 1)) (bitwise-rotate-bit-field 1 0 8 (- huge 1)) (bitwise-rotate-bit-field 1 0 huge huge) (bitwise-rotate-bit-field -1 0 huge 42) (bitwise-rotate-bit-field 0 0 huge huge)))",
        "write",
        "(1 2 128 1 -1 0)",
    );
}
#[test]
fn java_0039_bitwisecontracttest_fieldslicesbeyondstoredbitsretainfiniteandsignextendedresults_1() {
    check(
        "BitwiseContractTest#fieldSlicesBeyondStoredBitsRetainFiniteAndSignExtendedResults/1",
        "(import (rnrs) (rnrs eval)) (let ((huge (expt 2 100))) (list (bitwise-bit-field 42 huge (+ huge 1)) (bitwise-bit-field -42 huge (+ huge 1)) (bitwise-bit-field -42 huge (+ huge 3)) (bitwise-bit-field 42 0 huge) (bitwise-copy-bit-field 42 0 huge 3) (bitwise-copy-bit-field -42 0 huge -3) (bitwise-copy-bit-field 42 huge (+ huge 1) 2) (bitwise-copy-bit-field -42 huge (+ huge 1) 3)))",
        "write",
        "(0 1 7 42 3 -3 42 -42)",
    );
}
#[test]
fn java_0040_bitwisecontracttest_allshiftdirectionssupporthugecountsforconstantresults_1() {
    check(
        "BitwiseContractTest#allShiftDirectionsSupportHugeCountsForConstantResults/1",
        "(import (rnrs) (rnrs eval)) (let ((huge (expt 2 4096))) (list (bitwise-arithmetic-shift-left 0 huge) (bitwise-arithmetic-shift 0 huge) (bitwise-arithmetic-shift -42 (- huge)) (bitwise-arithmetic-shift-right 42 huge) (bitwise-arithmetic-shift-right -42 huge)))",
        "write",
        "(0 0 -1 0 -1)",
    );
}
#[test]
fn java_0041_bitwisecontracttest_actualgrowingresultsraisecatchableimplementationrestrictions_1() {
    check(
        "BitwiseContractTest#actualGrowingResultsRaiseCatchableImplementationRestrictions/1 [输入 1]",
        "(import (rnrs) (rnrs eval)) (define huge (expt 2 100)) (guard (c ((implementation-restriction-violation? c) 'restriction) (else 'wrong)) (bitwise-copy-bit 0 huge 1))",
        "write",
        "restriction",
    );
    check(
        "BitwiseContractTest#actualGrowingResultsRaiseCatchableImplementationRestrictions/1 [输入 2]",
        "(import (rnrs) (rnrs eval)) (define huge (expt 2 100)) (guard (c ((implementation-restriction-violation? c) 'restriction) (else 'wrong)) (bitwise-copy-bit -1 huge 0))",
        "write",
        "restriction",
    );
    check(
        "BitwiseContractTest#actualGrowingResultsRaiseCatchableImplementationRestrictions/1 [输入 3]",
        "(import (rnrs) (rnrs eval)) (define huge (expt 2 100)) (guard (c ((implementation-restriction-violation? c) 'restriction) (else 'wrong)) (bitwise-bit-field -1 0 huge))",
        "write",
        "restriction",
    );
    check(
        "BitwiseContractTest#actualGrowingResultsRaiseCatchableImplementationRestrictions/1 [输入 4]",
        "(import (rnrs) (rnrs eval)) (define huge (expt 2 100)) (guard (c ((implementation-restriction-violation? c) 'restriction) (else 'wrong)) (bitwise-copy-bit-field 0 0 huge -1))",
        "write",
        "restriction",
    );
    check(
        "BitwiseContractTest#actualGrowingResultsRaiseCatchableImplementationRestrictions/1 [输入 5]",
        "(import (rnrs) (rnrs eval)) (define huge (expt 2 100)) (guard (c ((implementation-restriction-violation? c) 'restriction) (else 'wrong)) (bitwise-reverse-bit-field 1 0 huge))",
        "write",
        "restriction",
    );
    check(
        "BitwiseContractTest#actualGrowingResultsRaiseCatchableImplementationRestrictions/1 [输入 6]",
        "(import (rnrs) (rnrs eval)) (define huge (expt 2 100)) (guard (c ((implementation-restriction-violation? c) 'restriction) (else 'wrong)) (bitwise-rotate-bit-field 1 0 huge 1))",
        "write",
        "restriction",
    );
    check(
        "BitwiseContractTest#actualGrowingResultsRaiseCatchableImplementationRestrictions/1 [输入 7]",
        "(import (rnrs) (rnrs eval)) (define huge (expt 2 100)) (guard (c ((implementation-restriction-violation? c) 'restriction) (else 'wrong)) (bitwise-arithmetic-shift-left 1 huge))",
        "write",
        "restriction",
    );
}
#[test]
fn java_0042_bodybindingregiontest_internalvariablesandproceduresshadowfixedandrestformals_1() {
    check(
        "BodyBindingRegionTest#internalVariablesAndProceduresShadowFixedAndRestFormals/1",
        "(import (rnrs)) (list ((lambda (x) (define x 42) x) 1) ((lambda x (define x 43) x) 1 2) ((lambda (a . x) (define x 44) x) 1 2) (let ((x 1)) (define (x) 45) (x)))",
        "write",
        "(42 43 44 45)",
    );
}
#[test]
fn java_0043_bodybindingregiontest_internalsyntaxshadowsformalsandretainstheoutertransformerenvironment_1()
 {
    check(
        "BodyBindingRegionTest#internalSyntaxShadowsFormalsAndRetainsTheOuterTransformerEnvironment/1",
        "(import (rnrs)) (list (let ((x 1)) (define-syntax x (syntax-rules () ((_) 42))) (x)) (let ((x 1)) (let-syntax ((def (syntax-rules () ((_ name) (define name 43))))) (def x)) x) (let ((x 1)) (define-syntax x (lambda (stx) #'44)) x))",
        "write",
        "(42 43 44)",
    );
}
#[test]
fn java_0044_bodybindingregiontest_bodydefinitionshavethewholebodyregionandsequentialinitialization_1()
 {
    check(
        "BodyBindingRegionTest#bodyDefinitionsHaveTheWholeBodyRegionAndSequentialInitialization/1",
        "(import (rnrs)) ((lambda (x y) (define (get) x) (define x 42) (define y (+ (get) 1)) (list (get) y)) 1 2)",
        "write",
        "(42 43)",
    );
}
#[test]
fn java_0045_bodybindingregiontest_bodydefinitionshavethewholebodyregionandsequentialinitialization_2()
 {
    check(
        "BodyBindingRegionTest#bodyDefinitionsHaveTheWholeBodyRegionAndSequentialInitialization/2",
        "(import (rnrs)) ((lambda (x) (define x x) x) 7)",
        "error_any",
        "",
    );
}
#[test]
fn java_0046_bodybindingregiontest_bodydefinitionshavethewholebodyregionandsequentialinitialization_3()
 {
    check(
        "BodyBindingRegionTest#bodyDefinitionsHaveTheWholeBodyRegionAndSequentialInitialization/3",
        "(import (rnrs)) ((lambda (x) (define x x) x) 7)",
        "error",
        "uninitialized",
    );
}
#[test]
fn java_0047_bodybindingregiontest_assigninganinternalbindingdoesnotmodifyacapturedformal_1() {
    check(
        "BodyBindingRegionTest#assigningAnInternalBindingDoesNotModifyACapturedFormal/1",
        "(import (rnrs)) ((lambda (x) ((lambda (outer) (define x 1) (set! x 42) (list (outer) x)) (lambda () x))) 7)",
        "write",
        "(7 42)",
    );
}
#[test]
fn java_0048_bodybindingregiontest_caselambdaandmultiplevaluebodieshaveindependentdefinitionregions_1()
 {
    check(
        "BodyBindingRegionTest#caseLambdaAndMultipleValueBodiesHaveIndependentDefinitionRegions/1",
        "(import (rnrs)) (list ((case-lambda ((x) (define x 41) x)) 1) (let-values (((x y) (values 1 2))) (define x 42) x) (let*-values (((x) 1)) (define x 43) x))",
        "write",
        "(41 42 43)",
    );
}
#[test]
fn java_0049_bodybindingregiontest_allsevenstandardbodyformshaveregionsinsidetheirbindings_1() {
    check(
        "BodyBindingRegionTest#allSevenStandardBodyFormsHaveRegionsInsideTheirBindings/1 [输入 1]",
        "(import (rnrs)) (let ((x 7)) (define x 42) x)",
        "write",
        "42",
    );
    check(
        "BodyBindingRegionTest#allSevenStandardBodyFormsHaveRegionsInsideTheirBindings/1 [输入 2]",
        "(import (rnrs)) (let* ((x 7)) (define x 42) x)",
        "write",
        "42",
    );
    check(
        "BodyBindingRegionTest#allSevenStandardBodyFormsHaveRegionsInsideTheirBindings/1 [输入 3]",
        "(import (rnrs)) (letrec ((x 7)) (define x 42) x)",
        "write",
        "42",
    );
    check(
        "BodyBindingRegionTest#allSevenStandardBodyFormsHaveRegionsInsideTheirBindings/1 [输入 4]",
        "(import (rnrs)) (letrec* ((x 7)) (define x 42) x)",
        "write",
        "42",
    );
}
#[test]
fn java_0050_bodybindingregiontest_allsevenstandardbodyformshaveregionsinsidetheirbindings_2() {
    check(
        "BodyBindingRegionTest#allSevenStandardBodyFormsHaveRegionsInsideTheirBindings/2 [输入 1]",
        "(import (rnrs)) (let ((x 7) (outer (lambda () 7))) (define x 42) (list (outer) x))",
        "write",
        "(7 42)",
    );
    check(
        "BodyBindingRegionTest#allSevenStandardBodyFormsHaveRegionsInsideTheirBindings/2 [输入 2]",
        "(import (rnrs)) (let* ((x 7) (outer (lambda () 7))) (define x 42) (list (outer) x))",
        "write",
        "(7 42)",
    );
    check(
        "BodyBindingRegionTest#allSevenStandardBodyFormsHaveRegionsInsideTheirBindings/2 [输入 3]",
        "(import (rnrs)) (letrec ((x 7) (outer (lambda () 7))) (define x 42) (list (outer) x))",
        "write",
        "(7 42)",
    );
    check(
        "BodyBindingRegionTest#allSevenStandardBodyFormsHaveRegionsInsideTheirBindings/2 [输入 4]",
        "(import (rnrs)) (letrec* ((x 7) (outer (lambda () 7))) (define x 42) (list (outer) x))",
        "write",
        "(7 42)",
    );
}
#[test]
fn java_0051_bodybindingregiontest_allsevenstandardbodyformshaveregionsinsidetheirbindings_3() {
    check(
        "BodyBindingRegionTest#allSevenStandardBodyFormsHaveRegionsInsideTheirBindings/3",
        "(import (rnrs)) (list (let-values (((x) 7)) (define x 42) x) (let*-values (((x) 7)) (define x 43) x))",
        "write",
        "(42 43)",
    );
}
#[test]
fn java_0052_bodybindingregiontest_syntacticrecordandenumerationdefinitionscanshadowformals_1() {
    check(
        "BodyBindingRegionTest#syntacticRecordAndEnumerationDefinitionsCanShadowFormals/1",
        "(import (rnrs)) (list (let ((item #f)) (define-record-type item (fields value)) (item-value (make-item 42))) (let ((color #f)) (define-enumeration color (red blue) colors) (color red)))",
        "write",
        "(42 red)",
    );
}
#[test]
fn java_0053_bodybindingregiontest_duplicateswithineachregionstillfail_1() {
    check(
        "BodyBindingRegionTest#duplicatesWithinEachRegionStillFail/1 [输入 1]",
        "(import (rnrs)) (lambda (x x) x)",
        "error",
        "compile",
    );
    check(
        "BodyBindingRegionTest#duplicatesWithinEachRegionStillFail/1 [输入 2]",
        "(import (rnrs)) (lambda (x . x) x)",
        "error",
        "compile",
    );
    check(
        "BodyBindingRegionTest#duplicatesWithinEachRegionStillFail/1 [输入 3]",
        "(import (rnrs)) (lambda (x) (define x 1) (define x 2) x)",
        "error",
        "compile",
    );
    check(
        "BodyBindingRegionTest#duplicatesWithinEachRegionStillFail/1 [输入 4]",
        "(import (rnrs)) (lambda (x) (define-syntax x (syntax-rules () ((_) 1))) (define x 2) x)",
        "error",
        "compile",
    );
    check(
        "BodyBindingRegionTest#duplicatesWithinEachRegionStillFail/1 [输入 5]",
        "(import (rnrs)) (lambda (x) 1 (define x 2) x)",
        "error",
        "compile",
    );
}
#[test]
fn java_0054_bodybindingregiontest_duplicateswithineachregionstillfail_2() {
    check(
        "BodyBindingRegionTest#duplicatesWithinEachRegionStillFail/2 [输入 1]",
        "(import (rnrs)) (lambda (x x) x)",
        "error_any",
        "",
    );
    check(
        "BodyBindingRegionTest#duplicatesWithinEachRegionStillFail/2 [输入 2]",
        "(import (rnrs)) (lambda (x . x) x)",
        "error_any",
        "",
    );
    check(
        "BodyBindingRegionTest#duplicatesWithinEachRegionStillFail/2 [输入 3]",
        "(import (rnrs)) (lambda (x) (define x 1) (define x 2) x)",
        "error_any",
        "",
    );
    check(
        "BodyBindingRegionTest#duplicatesWithinEachRegionStillFail/2 [输入 4]",
        "(import (rnrs)) (lambda (x) (define-syntax x (syntax-rules () ((_) 1))) (define x 2) x)",
        "error_any",
        "",
    );
    check(
        "BodyBindingRegionTest#duplicatesWithinEachRegionStillFail/2 [输入 5]",
        "(import (rnrs)) (lambda (x) 1 (define x 2) x)",
        "error_any",
        "",
    );
}
#[test]
fn java_0055_bytevectorcontracttest_generaloperationspreservedisjointnessfreshstorageandsignedfills_1()
 {
    check(
        "BytevectorContractTest#generalOperationsPreserveDisjointnessFreshStorageAndSignedFills/1",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (let* ((a (make-bytevector 2 -128)) (b (bytevector-copy a))) (bytevector-fill! b -1) (list (bytevector? a) (bytevector? (vector 1)) (bytevector? '(1)) (bytevector? \"x\") (bytevector=? a (make-bytevector 2 -128)) (eq? a b) (not (bytevector=? a b)) (bytevector-length a) a b))",
        "write",
        "(#t #f #f #f #t #f #t 2 #vu8(128 128) #vu8(255 255))",
    );
}
#[test]
fn java_0056_bytevectorcontracttest_generaloperationspreservedisjointnessfreshstorageandsignedfills_6()
 {
    check(
        "BytevectorContractTest#generalOperationsPreserveDisjointnessFreshStorageAndSignedFills/6",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (make-bytevector 0)) (bytevector-length (bytevector-copy #vu8())) (bytevector=? #vu8() #vu8()))",
        "write",
        "(0 0 #t)",
    );
}
#[test]
fn java_0057_bytevectorcontracttest_nativeintegerfieldsusehostbyteorderandrejectonlyunalignednativeaccess_7()
 {
    check(
        "BytevectorContractTest#nativeIntegerFieldsUseHostByteOrderAndRejectOnlyUnalignedNativeAccess/7 [输入 1]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (let ((b (make-bytevector 16))) (bytevector-u16-set! b 1 42 (endianness big)) (bytevector-u16-ref b 1 (endianness big)))",
        "write",
        "42",
    );
    check(
        "BytevectorContractTest#nativeIntegerFieldsUseHostByteOrderAndRejectOnlyUnalignedNativeAccess/7 [输入 2]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (let ((b (make-bytevector 16))) (bytevector-s16-set! b 1 42 (endianness big)) (bytevector-s16-ref b 1 (endianness big)))",
        "write",
        "42",
    );
    check(
        "BytevectorContractTest#nativeIntegerFieldsUseHostByteOrderAndRejectOnlyUnalignedNativeAccess/7 [输入 3]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (let ((b (make-bytevector 16))) (bytevector-u32-set! b 1 42 (endianness big)) (bytevector-u32-ref b 1 (endianness big)))",
        "write",
        "42",
    );
    check(
        "BytevectorContractTest#nativeIntegerFieldsUseHostByteOrderAndRejectOnlyUnalignedNativeAccess/7 [输入 4]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (let ((b (make-bytevector 16))) (bytevector-s32-set! b 1 42 (endianness big)) (bytevector-s32-ref b 1 (endianness big)))",
        "write",
        "42",
    );
    check(
        "BytevectorContractTest#nativeIntegerFieldsUseHostByteOrderAndRejectOnlyUnalignedNativeAccess/7 [输入 5]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (let ((b (make-bytevector 16))) (bytevector-u64-set! b 1 42 (endianness big)) (bytevector-u64-ref b 1 (endianness big)))",
        "write",
        "42",
    );
    check(
        "BytevectorContractTest#nativeIntegerFieldsUseHostByteOrderAndRejectOnlyUnalignedNativeAccess/7 [输入 6]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (let ((b (make-bytevector 16))) (bytevector-s64-set! b 1 42 (endianness big)) (bytevector-s64-ref b 1 (endianness big)))",
        "write",
        "42",
    );
}
#[test]
fn java_0058_bytevectorcontracttest_genericfieldsandintegerlistspreservewidenumbersandelementorder_2()
 {
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 1]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (uint-list->bytevector '() (endianness big) 1)) (bytevector->uint-list #vu8() (endianness big) 1))",
        "write",
        "(0 ())",
    );
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 2]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (sint-list->bytevector '() (endianness big) 1)) (bytevector->sint-list #vu8() (endianness big) 1))",
        "write",
        "(0 ())",
    );
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 3]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (uint-list->bytevector '() (endianness little) 1)) (bytevector->uint-list #vu8() (endianness little) 1))",
        "write",
        "(0 ())",
    );
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 4]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (sint-list->bytevector '() (endianness little) 1)) (bytevector->sint-list #vu8() (endianness little) 1))",
        "write",
        "(0 ())",
    );
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 5]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (uint-list->bytevector '() (endianness big) 2)) (bytevector->uint-list #vu8() (endianness big) 2))",
        "write",
        "(0 ())",
    );
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 6]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (sint-list->bytevector '() (endianness big) 2)) (bytevector->sint-list #vu8() (endianness big) 2))",
        "write",
        "(0 ())",
    );
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 7]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (uint-list->bytevector '() (endianness little) 2)) (bytevector->uint-list #vu8() (endianness little) 2))",
        "write",
        "(0 ())",
    );
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 8]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (sint-list->bytevector '() (endianness little) 2)) (bytevector->sint-list #vu8() (endianness little) 2))",
        "write",
        "(0 ())",
    );
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 9]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (uint-list->bytevector '() (endianness big) 3)) (bytevector->uint-list #vu8() (endianness big) 3))",
        "write",
        "(0 ())",
    );
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 10]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (sint-list->bytevector '() (endianness big) 3)) (bytevector->sint-list #vu8() (endianness big) 3))",
        "write",
        "(0 ())",
    );
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 11]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (uint-list->bytevector '() (endianness little) 3)) (bytevector->uint-list #vu8() (endianness little) 3))",
        "write",
        "(0 ())",
    );
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 12]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (sint-list->bytevector '() (endianness little) 3)) (bytevector->sint-list #vu8() (endianness little) 3))",
        "write",
        "(0 ())",
    );
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 13]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (uint-list->bytevector '() (endianness big) 8)) (bytevector->uint-list #vu8() (endianness big) 8))",
        "write",
        "(0 ())",
    );
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 14]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (sint-list->bytevector '() (endianness big) 8)) (bytevector->sint-list #vu8() (endianness big) 8))",
        "write",
        "(0 ())",
    );
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 15]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (uint-list->bytevector '() (endianness little) 8)) (bytevector->uint-list #vu8() (endianness little) 8))",
        "write",
        "(0 ())",
    );
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 16]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (sint-list->bytevector '() (endianness little) 8)) (bytevector->sint-list #vu8() (endianness little) 8))",
        "write",
        "(0 ())",
    );
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 17]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (uint-list->bytevector '() (endianness big) 16)) (bytevector->uint-list #vu8() (endianness big) 16))",
        "write",
        "(0 ())",
    );
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 18]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (sint-list->bytevector '() (endianness big) 16)) (bytevector->sint-list #vu8() (endianness big) 16))",
        "write",
        "(0 ())",
    );
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 19]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (uint-list->bytevector '() (endianness little) 16)) (bytevector->uint-list #vu8() (endianness little) 16))",
        "write",
        "(0 ())",
    );
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/2 [输入 20]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (list (bytevector-length (sint-list->bytevector '() (endianness little) 16)) (bytevector->sint-list #vu8() (endianness little) 16))",
        "write",
        "(0 ())",
    );
}
#[test]
fn java_0059_bytevectorcontracttest_genericfieldsandintegerlistspreservewidenumbersandelementorder_3()
 {
    check(
        "BytevectorContractTest#genericFieldsAndIntegerListsPreserveWideNumbersAndElementOrder/3",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (let* ((n (- (expt 2 4096) 3)) (b (make-bytevector 512))) (bytevector-uint-set! b 0 n (endianness little) 512) (and (= n (bytevector-uint-ref b 0 (endianness little) 512)) (= -3 (bytevector-sint-ref b 0 (endianness little) 512))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0060_bytevectorcontracttest_ieeerepresentationsmatchindependentbytebuffersincludingsignedzeroandsubnormals_6()
 {
    check(
        "BytevectorContractTest#ieeeRepresentationsMatchIndependentByteBuffersIncludingSignedZeroAndSubnormals/6",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (let ((b (make-bytevector 4))) (bytevector-ieee-single-set! b 0 3/2 (endianness big)) (bytevector-ieee-single-ref b 0 (endianness big)))",
        "write",
        "1.5",
    );
}
#[test]
fn java_0061_bytevectorcontracttest_unicodeencodingsmatchindependentcharsetsandutf32scalarwordswithoutaddingbom_7()
 {
    check(
        "BytevectorContractTest#unicodeEncodingsMatchIndependentCharsetsAndUtf32ScalarWordsWithoutAddingBom/7 [输入 1]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (and (string=? \"A\\x0;\\xFEFF;\\x1F600;\\x10FFFF;\" (utf16->string (string->utf16 \"A\\x0;\\xFEFF;\\x1F600;\\x10FFFF;\" (endianness big)) (endianness big))) (string=? \"A\\x0;\\xFEFF;\\x1F600;\\x10FFFF;\" (utf32->string (string->utf32 \"A\\x0;\\xFEFF;\\x1F600;\\x10FFFF;\" (endianness big)) (endianness big))))",
        "write",
        "#t",
    );
    check(
        "BytevectorContractTest#unicodeEncodingsMatchIndependentCharsetsAndUtf32ScalarWordsWithoutAddingBom/7 [输入 2]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (and (string=? \"A\\x0;\\xFEFF;\\x1F600;\\x10FFFF;\" (utf16->string (string->utf16 \"A\\x0;\\xFEFF;\\x1F600;\\x10FFFF;\" (endianness little)) (endianness little))) (string=? \"A\\x0;\\xFEFF;\\x1F600;\\x10FFFF;\" (utf32->string (string->utf32 \"A\\x0;\\xFEFF;\\x1F600;\\x10FFFF;\" (endianness little)) (endianness little))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0062_bytevectorcontracttest_unicodeencodingsmatchindependentcharsetsandutf32scalarwordswithoutaddingbom_8()
 {
    check(
        "BytevectorContractTest#unicodeEncodingsMatchIndependentCharsetsAndUtf32ScalarWordsWithoutAddingBom/8",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (and (bytevector=? (string->utf16 \"A\") #vu8(0 65)) (bytevector=? (string->utf32 \"A\") #vu8(0 0 0 65)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0063_bytevectorcontracttest_malformedencodingreplacementpreservesfollowingvalidcharacters_1()
 {
    check(
        "BytevectorContractTest#malformedEncodingReplacementPreservesFollowingValidCharacters/1",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (map char->integer (string->list (utf8->string #vu8(255 65))))",
        "write",
        "(65533 65)",
    );
}
#[test]
fn java_0064_bytevectorcontracttest_malformedencodingreplacementpreservesfollowingvalidcharacters_2()
 {
    check(
        "BytevectorContractTest#malformedEncodingReplacementPreservesFollowingValidCharacters/2",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (map char->integer (string->list (utf16->string #vu8(216 0 0 65) (endianness big))))",
        "write",
        "(65533 65)",
    );
}
#[test]
fn java_0065_bytevectorcontracttest_malformedencodingreplacementpreservesfollowingvalidcharacters_3()
 {
    check(
        "BytevectorContractTest#malformedEncodingReplacementPreservesFollowingValidCharacters/3",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (map char->integer (string->list (utf32->string #vu8(0 17 0 0 0 0 0 65) (endianness big))))",
        "write",
        "(65533 65)",
    );
}
#[test]
fn java_0066_bytevectorcontracttest_malformedencodingreplacementpreservesfollowingvalidcharacters_4()
 {
    check(
        "BytevectorContractTest#malformedEncodingReplacementPreservesFollowingValidCharacters/4",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (map char->integer (string->list (utf16->string #vu8(255 254 0 65) (endianness big) 'mandatory)))",
        "write",
        "(65534 65)",
    );
}
#[test]
fn java_0067_bytevectorcontracttest_malformedencodingreplacementpreservesfollowingvalidcharacters_5()
 {
    check(
        "BytevectorContractTest#malformedEncodingReplacementPreservesFollowingValidCharacters/5 [输入 1]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (string-length (utf16->string #vu8() (endianness big) 'mandatory))",
        "write",
        "0",
    );
    check(
        "BytevectorContractTest#malformedEncodingReplacementPreservesFollowingValidCharacters/5 [输入 2]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (string-length (utf32->string #vu8() (endianness big) 'mandatory))",
        "write",
        "0",
    );
}
#[test]
fn java_0068_bytevectorcontracttest_invalidtypesrangeslistsandmutationfailuresdonotmodifydestinations_2()
 {
    check(
        "BytevectorContractTest#invalidTypesRangesListsAndMutationFailuresDoNotModifyDestinations/2",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (let ((b (make-bytevector 2 9))) (guard (c ((assertion-violation? c) #t)) (bytevector-u16-set! b 0 65536 (endianness big))) (bytevector->u8-list b))",
        "write",
        "(9 9)",
    );
}
#[test]
fn java_0069_bytevectorcontracttest_everystandardprocedurechecksitsarityandendiannessusesonlythesymbolname_3()
 {
    check(
        "BytevectorContractTest#everyStandardProcedureChecksItsArityAndEndiannessUsesOnlyTheSymbolName/3",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (let ((big #f) (little 42)) (list (endianness big) (endianness little)))",
        "write",
        "(big little)",
    );
}
#[test]
fn java_0070_bytevectorcontracttest_everystandardprocedurechecksitsarityandendiannessusesonlythesymbolname_4()
 {
    check(
        "BytevectorContractTest#everyStandardProcedureChecksItsArityAndEndiannessUsesOnlyTheSymbolName/4 [输入 1]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (guard (c ((syntax-violation? c) #t)) (eval '(endianness) (environment '(rnrs))))",
        "write",
        "#t",
    );
    check(
        "BytevectorContractTest#everyStandardProcedureChecksItsArityAndEndiannessUsesOnlyTheSymbolName/4 [输入 2]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (guard (c ((syntax-violation? c) #t)) (eval '(endianness big little) (environment '(rnrs))))",
        "write",
        "#t",
    );
    check(
        "BytevectorContractTest#everyStandardProcedureChecksItsArityAndEndiannessUsesOnlyTheSymbolName/4 [输入 3]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (guard (c ((syntax-violation? c) #t)) (eval '(endianness 'big) (environment '(rnrs))))",
        "write",
        "#t",
    );
    check(
        "BytevectorContractTest#everyStandardProcedureChecksItsArityAndEndiannessUsesOnlyTheSymbolName/4 [输入 4]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (guard (c ((syntax-violation? c) #t)) (eval '(endianness middle) (environment '(rnrs))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0071_bytevectorcontracttest_ieeefieldsrejectinvaliddomainsbeforechangingstorage_1() {
    check(
        "BytevectorContractTest#ieeeFieldsRejectInvalidDomainsBeforeChangingStorage/1 [输入 1]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (let ((b (make-bytevector 16 85))) (guard (c ((assertion-violation? c) #t)) (bytevector-ieee-single-set! b 0 #f (endianness big))) (bytevector=? b (make-bytevector 16 85)))",
        "write",
        "#t",
    );
    check(
        "BytevectorContractTest#ieeeFieldsRejectInvalidDomainsBeforeChangingStorage/1 [输入 2]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (let ((b (make-bytevector 16 85))) (guard (c ((assertion-violation? c) #t)) (bytevector-ieee-single-native-set! b 0 #f)) (bytevector=? b (make-bytevector 16 85)))",
        "write",
        "#t",
    );
    check(
        "BytevectorContractTest#ieeeFieldsRejectInvalidDomainsBeforeChangingStorage/1 [输入 3]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (let ((b (make-bytevector 16 85))) (guard (c ((assertion-violation? c) #t)) (bytevector-ieee-double-set! b 0 #f (endianness big))) (bytevector=? b (make-bytevector 16 85)))",
        "write",
        "#t",
    );
    check(
        "BytevectorContractTest#ieeeFieldsRejectInvalidDomainsBeforeChangingStorage/1 [输入 4]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) (let ((b (make-bytevector 16 85))) (guard (c ((assertion-violation? c) #t)) (bytevector-ieee-double-native-set! b 0 #f)) (bytevector=? b (make-bytevector 16 85)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0072_bytevectorlibrarytest_signedandunsignedintegersrespectendiannessandbounds_1() {
    check(
        "BytevectorLibraryTest#signedAndUnsignedIntegersRespectEndiannessAndBounds/1",
        "(define b (make-bytevector 4 255)) (bytevector-u16-set! b 0 #x1234 (endianness big)) (list (bytevector-u16-ref b 0 (endianness big)) (bytevector-u16-ref b 0 (endianness little)) (bytevector-s8-ref b 3) (bytevector-u8-ref b 3))",
        "write",
        "(4660 13330 -1 255)",
    );
}
#[test]
fn java_0073_bytevectorlibrarytest_signedandunsignedintegersrespectendiannessandbounds_2() {
    check(
        "BytevectorLibraryTest#signedAndUnsignedIntegersRespectEndiannessAndBounds/2",
        "(list (bytevector-u64-ref '#vu8(255 255 255 255 255 255 255 255) 0 (endianness big)) (bytevector-s64-ref '#vu8(255 255 255 255 255 255 255 255) 0 (endianness big)))",
        "write",
        "(18446744073709551615 -1)",
    );
}
#[test]
fn java_0074_bytevectorlibrarytest_signedandunsignedintegersrespectendiannessandbounds_3() {
    check(
        "BytevectorLibraryTest#signedAndUnsignedIntegersRespectEndiannessAndBounds/3",
        "(guard (c ((assertion-violation? c) #t)) (bytevector-s8-set! (make-bytevector 1) 0 128))",
        "write",
        "#t",
    );
}
#[test]
fn java_0075_bytevectorlibrarytest_signedandunsignedintegersrespectendiannessandbounds_4() {
    check(
        "BytevectorLibraryTest#signedAndUnsignedIntegersRespectEndiannessAndBounds/4",
        "(guard (c ((assertion-violation? c) #t)) (bytevector-u16-native-ref (make-bytevector 4) 1))",
        "write",
        "#t",
    );
}
#[test]
fn java_0076_bytevectorlibrarytest_genericintegerfieldsandlistconversionsroundtrip_1() {
    check(
        "BytevectorLibraryTest#genericIntegerFieldsAndListConversionsRoundTrip/1",
        "(define b (make-bytevector 20)) (bytevector-uint-set! b 0 123456789 (endianness little) 10) (bytevector-sint-set! b 10 -123456789 (endianness big) 10) (list (bytevector-uint-ref b 0 (endianness little) 10) (bytevector-sint-ref b 10 (endianness big) 10))",
        "write",
        "(123456789 -123456789)",
    );
}
#[test]
fn java_0077_bytevectorlibrarytest_genericintegerfieldsandlistconversionsroundtrip_2() {
    check(
        "BytevectorLibraryTest#genericIntegerFieldsAndListConversionsRoundTrip/2",
        "(bytevector->sint-list (sint-list->bytevector '(-32768 -1 0 32767) (endianness little) 2) (endianness little) 2)",
        "write",
        "(-32768 -1 0 32767)",
    );
}
#[test]
fn java_0078_bytevectorlibrarytest_genericintegerfieldsandlistconversionsroundtrip_3() {
    check(
        "BytevectorLibraryTest#genericIntegerFieldsAndListConversionsRoundTrip/3",
        "(u8-list->bytevector '(1 2 255))",
        "write",
        "#vu8(1 2 255)",
    );
}
#[test]
fn java_0079_bytevectorlibrarytest_overlappingcopyusestheoriginalsourcebytes_1() {
    check(
        "BytevectorLibraryTest#overlappingCopyUsesTheOriginalSourceBytes/1",
        "(define b (u8-list->bytevector '(1 2 3 4 5))) (bytevector-copy! b 0 b 1 4) b",
        "write",
        "#vu8(1 1 2 3 4)",
    );
}
#[test]
fn java_0080_bytevectorlibrarytest_overlappingcopyusestheoriginalsourcebytes_2() {
    check(
        "BytevectorLibraryTest#overlappingCopyUsesTheOriginalSourceBytes/2",
        "(define b (u8-list->bytevector '(1 2 3 4 5))) (bytevector-copy! b 1 b 0 4) b",
        "write",
        "#vu8(2 3 4 5 5)",
    );
}
#[test]
fn java_0081_bytevectorlibrarytest_overlappingcopyusestheoriginalsourcebytes_3() {
    check(
        "BytevectorLibraryTest#overlappingCopyUsesTheOriginalSourceBytes/3",
        "(define b (make-bytevector 2)) (bytevector-fill! b -1) b",
        "write",
        "#vu8(255 255)",
    );
}
#[test]
fn java_0082_bytevectorlibrarytest_ieeefieldspreservenegativezeroandsupportunalignednonnativeaccess_1()
 {
    check(
        "BytevectorLibraryTest#ieeeFieldsPreserveNegativeZeroAndSupportUnalignedNonNativeAccess/1",
        "(define b (make-bytevector 20)) (bytevector-ieee-double-set! b 1 -0.0 (endianness little)) (bytevector-ieee-single-set! b 9 1.5 (endianness big)) (list (bytevector-ieee-double-ref b 1 (endianness little)) (bytevector-ieee-single-ref b 9 (endianness big)))",
        "write",
        "(-0.0 1.5)",
    );
}
#[test]
fn java_0083_bytevectorlibrarytest_utfencodingpreservessupplementaryscalarsandbompolicies_1() {
    check(
        "BytevectorLibraryTest#utfEncodingPreservesSupplementaryScalarsAndBomPolicies/1",
        "(define text \"A\\x1f600;B\") (and (string=? text (utf8->string (string->utf8 text))) (string=? text (utf16->string (string->utf16 text (endianness little)) (endianness little))) (string=? text (utf32->string (string->utf32 text (endianness big)) (endianness big))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0084_bytevectorlibrarytest_utfencodingpreservessupplementaryscalarsandbompolicies_2() {
    check(
        "BytevectorLibraryTest#utfEncodingPreservesSupplementaryScalarsAndBomPolicies/2",
        "(map char->integer (string->list (utf16->string '#vu8(255 254 65 0) (endianness big))))",
        "write",
        "(65)",
    );
}
#[test]
fn java_0085_bytevectorlibrarytest_utfencodingpreservessupplementaryscalarsandbompolicies_3() {
    check(
        "BytevectorLibraryTest#utfEncodingPreservesSupplementaryScalarsAndBomPolicies/3",
        "(map char->integer (string->list (utf16->string '#vu8(255 254 65 0) (endianness little) #t)))",
        "write",
        "(65279 65)",
    );
}
#[test]
fn java_0086_bytevectorlibrarytest_utfencodingpreservessupplementaryscalarsandbompolicies_4() {
    check(
        "BytevectorLibraryTest#utfEncodingPreservesSupplementaryScalarsAndBomPolicies/4",
        "(map char->integer (string->list (utf32->string '#vu8(0 0 254 255 0 0 0 65) (endianness big) #t)))",
        "write",
        "(65279 65)",
    );
}
#[test]
fn java_0087_bytevectorlibrarytest_malformedutfandinvalidfieldshaveexplicitbehavior_1() {
    check(
        "BytevectorLibraryTest#malformedUtfAndInvalidFieldsHaveExplicitBehavior/1",
        "(map char->integer (string->list (utf8->string '#vu8(255))))",
        "write",
        "(65533)",
    );
}
#[test]
fn java_0088_bytevectorlibrarytest_malformedutfandinvalidfieldshaveexplicitbehavior_2() {
    check(
        "BytevectorLibraryTest#malformedUtfAndInvalidFieldsHaveExplicitBehavior/2",
        "(guard (c ((assertion-violation? c) #t)) (bytevector-u32-ref (make-bytevector 2) 0 (endianness big)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0089_bytevectorlibrarytest_malformedutfandinvalidfieldshaveexplicitbehavior_3() {
    check(
        "BytevectorLibraryTest#malformedUtfAndInvalidFieldsHaveExplicitBehavior/3",
        "(guard (c ((assertion-violation? c) #t)) (bytevector-u16-set! '#vu8(0 0) 0 1 (endianness big)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0090_bytevectorlibrarytest_malformedutfandinvalidfieldshaveexplicitbehavior_4() {
    check(
        "BytevectorLibraryTest#malformedUtfAndInvalidFieldsHaveExplicitBehavior/4",
        "(guard (c ((assertion-violation? c) #t)) (bytevector-uint-ref '#vu8(0) 0 'unknown 1))",
        "write",
        "#t",
    );
}
#[test]
fn java_0091_bytevectorlibrarytest_malformedutfandinvalidfieldshaveexplicitbehavior_5() {
    check(
        "BytevectorLibraryTest#malformedUtfAndInvalidFieldsHaveExplicitBehavior/5",
        "(map char->integer (string->list (utf32->string '#vu8(0 0 0 65) (endianness big) 'mandatory)))",
        "write",
        "(65)",
    );
}
#[test]
fn java_0092_calltracetest_capturesrealcallsandconsumedcallsiteswithoutadebugger_1() {
    check(
        "CallTraceTest#capturesRealCallsAndConsumedCallSitesWithoutADebugger/1",
        "(define (leaf x) (car 1))\n(define (middle) (+ 1 (leaf 7)))\n(middle)",
        "error_any",
        "",
    );
}
#[test]
fn java_0093_calltracetest_tailrecursiondoesnotinventdiscardedcallhistory_1() {
    check(
        "CallTraceTest#tailRecursionDoesNotInventDiscardedCallHistory/1",
        "(let recur ((n 100000)) (if (zero? n) (car 1) (recur (- n 1))))",
        "error_any",
        "",
    );
}
#[test]
fn java_0094_calltracetest_nontailrecursionisboundedandexplicitlytruncated_1() {
    check(
        "CallTraceTest#nonTailRecursionIsBoundedAndExplicitlyTruncated/1",
        "(let recur ((n 1000)) (if (zero? n) (car 1) (+ 1 (recur (- n 1)))))",
        "error_any",
        "",
    );
}
#[test]
fn java_0095_calltracetest_instructionexhaustionstillproducesdiagnosticframes_6() {
    check(
        "CallTraceTest#instructionExhaustionStillProducesDiagnosticFrames/6",
        "42",
        "write",
        "42",
    );
}
#[test]
fn java_0096_calltracetest_lexicalandstaticerrorshavenoinventedruntimeframes_1() {
    check(
        "CallTraceTest#lexicalAndStaticErrorsHaveNoInventedRuntimeFrames/1 [输入 1]",
        "(",
        "error_any",
        "",
    );
    check(
        "CallTraceTest#lexicalAndStaticErrorsHaveNoInventedRuntimeFrames/1 [输入 2]",
        "(if)",
        "error_any",
        "",
    );
}
#[test]
fn java_0097_callbackdatumreadertest_completeddatadonotconsumefollowingcharactersorthenextdatum_1()
{
    check(
        "CallbackDatumReaderTest#completedDataDoNotConsumeFollowingCharactersOrTheNextDatum/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"(1 . 2) #vu8(3 4) 5\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (list (read p) (char->integer (get-char p)) (read p) (char->integer (get-char p)) (read p) (port-eof? p))",
        "write",
        "((1 . 2) 32 #vu8(3 4) 32 5 #t)",
    );
}
#[test]
fn java_0098_callbackdatumreadertest_completeddatadonotconsumefollowingcharactersorthenextdatum_2()
{
    check(
        "CallbackDatumReaderTest#completedDataDoNotConsumeFollowingCharactersOrTheNextDatum/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"42#t\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (list (read p) (char->integer (get-char p)) (char->integer (get-char p)))",
        "write",
        "(42 35 116)",
    );
}
#[test]
fn java_0099_callbackdatumreadertest_datareturnedbythecallbackreaderaremutable_1() {
    check(
        "CallbackDatumReaderTest#dataReturnedByTheCallbackReaderAreMutable/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"#((1 . 2) #vu8(0) \\\"a\\\")\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (define x (read p)) (set-car! (vector-ref x 0) 9) (bytevector-u8-set! (vector-ref x 1) 0 8) (string-set! (vector-ref x 2) 0 #\\z) x",
        "write",
        "#((9 . 2) #vu8(8) \"z\")",
    );
}
#[test]
fn java_0100_callbackdatumreadertest_malformedinputscarrybothlexicalandactualportconditions_1() {
    check(
        "CallbackDatumReaderTest#malformedInputsCarryBothLexicalAndActualPortConditions/1 [输入 1]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"(\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (guard (c ((lexical-violation? c) (list (i/o-read-error? c) (i/o-error? c) (eq? p (i/o-error-port c))))) (read p))",
        "write",
        "(#t #t #t)",
    );
    check(
        "CallbackDatumReaderTest#malformedInputsCarryBothLexicalAndActualPortConditions/1 [输入 2]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \")\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (guard (c ((lexical-violation? c) (list (i/o-read-error? c) (i/o-error? c) (eq? p (i/o-error-port c))))) (read p))",
        "write",
        "(#t #t #t)",
    );
    check(
        "CallbackDatumReaderTest#malformedInputsCarryBothLexicalAndActualPortConditions/1 [输入 3]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"[)\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (guard (c ((lexical-violation? c) (list (i/o-read-error? c) (i/o-error? c) (eq? p (i/o-error-port c))))) (read p))",
        "write",
        "(#t #t #t)",
    );
    check(
        "CallbackDatumReaderTest#malformedInputsCarryBothLexicalAndActualPortConditions/1 [输入 4]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"(1 . 2 3)\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (guard (c ((lexical-violation? c) (list (i/o-read-error? c) (i/o-error? c) (eq? p (i/o-error-port c))))) (read p))",
        "write",
        "(#t #t #t)",
    );
    check(
        "CallbackDatumReaderTest#malformedInputsCarryBothLexicalAndActualPortConditions/1 [输入 5]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"(. 1)\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (guard (c ((lexical-violation? c) (list (i/o-read-error? c) (i/o-error? c) (eq? p (i/o-error-port c))))) (read p))",
        "write",
        "(#t #t #t)",
    );
    check(
        "CallbackDatumReaderTest#malformedInputsCarryBothLexicalAndActualPortConditions/1 [输入 6]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"#(1 . 2)\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (guard (c ((lexical-violation? c) (list (i/o-read-error? c) (i/o-error? c) (eq? p (i/o-error-port c))))) (read p))",
        "write",
        "(#t #t #t)",
    );
    check(
        "CallbackDatumReaderTest#malformedInputsCarryBothLexicalAndActualPortConditions/1 [输入 7]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"#vu8(256)\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (guard (c ((lexical-violation? c) (list (i/o-read-error? c) (i/o-error? c) (eq? p (i/o-error-port c))))) (read p))",
        "write",
        "(#t #t #t)",
    );
    check(
        "CallbackDatumReaderTest#malformedInputsCarryBothLexicalAndActualPortConditions/1 [输入 8]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"#vu8(1.0)\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (guard (c ((lexical-violation? c) (list (i/o-read-error? c) (i/o-error? c) (eq? p (i/o-error-port c))))) (read p))",
        "write",
        "(#t #t #t)",
    );
    check(
        "CallbackDatumReaderTest#malformedInputsCarryBothLexicalAndActualPortConditions/1 [输入 9]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"#\\\\\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (guard (c ((lexical-violation? c) (list (i/o-read-error? c) (i/o-error? c) (eq? p (i/o-error-port c))))) (read p))",
        "write",
        "(#t #t #t)",
    );
    check(
        "CallbackDatumReaderTest#malformedInputsCarryBothLexicalAndActualPortConditions/1 [输入 10]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"\\\"bad\\\\q\\\"\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (guard (c ((lexical-violation? c) (list (i/o-read-error? c) (i/o-error? c) (eq? p (i/o-error-port c))))) (read p))",
        "write",
        "(#t #t #t)",
    );
    check(
        "CallbackDatumReaderTest#malformedInputsCarryBothLexicalAndActualPortConditions/1 [输入 11]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"\\\\x;\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (guard (c ((lexical-violation? c) (list (i/o-read-error? c) (i/o-error? c) (eq? p (i/o-error-port c))))) (read p))",
        "write",
        "(#t #t #t)",
    );
    check(
        "CallbackDatumReaderTest#malformedInputsCarryBothLexicalAndActualPortConditions/1 [输入 12]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"#|missing\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (guard (c ((lexical-violation? c) (list (i/o-read-error? c) (i/o-error? c) (eq? p (i/o-error-port c))))) (read p))",
        "write",
        "(#t #t #t)",
    );
    check(
        "CallbackDatumReaderTest#malformedInputsCarryBothLexicalAndActualPortConditions/1 [输入 13]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"#;\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (guard (c ((lexical-violation? c) (list (i/o-read-error? c) (i/o-error? c) (eq? p (i/o-error-port c))))) (read p))",
        "write",
        "(#t #t #t)",
    );
    check(
        "CallbackDatumReaderTest#malformedInputsCarryBothLexicalAndActualPortConditions/1 [输入 14]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"'\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (guard (c ((lexical-violation? c) (list (i/o-read-error? c) (i/o-error? c) (eq? p (i/o-error-port c))))) (read p))",
        "write",
        "(#t #t #t)",
    );
    check(
        "CallbackDatumReaderTest#malformedInputsCarryBothLexicalAndActualPortConditions/1 [输入 15]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"#'\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (guard (c ((lexical-violation? c) (list (i/o-read-error? c) (i/o-error? c) (eq? p (i/o-error-port c))))) (read p))",
        "write",
        "(#t #t #t)",
    );
    check(
        "CallbackDatumReaderTest#malformedInputsCarryBothLexicalAndActualPortConditions/1 [输入 16]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"#tgarbage\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (guard (c ((lexical-violation? c) (list (i/o-read-error? c) (i/o-error? c) (eq? p (i/o-error-port c))))) (read p))",
        "write",
        "(#t #t #t)",
    );
    check(
        "CallbackDatumReaderTest#malformedInputsCarryBothLexicalAndActualPortConditions/1 [输入 17]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"#!r6rX\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (guard (c ((lexical-violation? c) (list (i/o-read-error? c) (i/o-error? c) (eq? p (i/o-error-port c))))) (read p))",
        "write",
        "(#t #t #t)",
    );
}
#[test]
fn java_0101_callbackdatumreadertest_sourceoffsetscountutf8andpreservestreamlineendingswithoutafalsedigest_1()
 {
    check(
        "CallbackDatumReaderTest#sourceOffsetsCountUtf8AndPreserveStreamLineEndingsWithoutAFalseDigest/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"\\n (\\\"😀\\\"\\r\\n .\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (read p)",
        "error_any",
        "",
    );
}
#[test]
fn java_0102_callbackdatumreadertest_sourceoffsetscountutf8andpreservestreamlineendingswithoutafalsedigest_2()
 {
    check(
        "CallbackDatumReaderTest#sourceOffsetsCountUtf8AndPreserveStreamLineEndingsWithoutAFalseDigest/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"\\n (\\\"😀\\\"\\r\\n .\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (read p)",
        "error",
        "reader",
    );
}
#[test]
fn java_0103_callbackdatumreadertest_largelistsandtokenshavelinearinstructiongrowthandboundedframes_1()
 {
    check(
        "CallbackDatumReaderTest#largeListsAndTokensHaveLinearInstructionGrowthAndBoundedFrames/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (string-length (symbol->string (read p)))",
        "write",
        "4000",
    );
}
#[test]
fn java_0104_callbackdatumreadertest_largelistsandtokenshavelinearinstructiongrowthandboundedframes_3()
 {
    check(
        "CallbackDatumReaderTest#largeListsAndTokensHaveLinearInstructionGrowthAndBoundedFrames/3",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"(1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 )\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (length (read p))",
        "write",
        "3000",
    );
}
#[test]
fn java_0105_callbackdatumreadertest_tokenandnestinglimitsfailasresourcesratherthanjavastackoverflow_1()
 {
    check(
        "CallbackDatumReaderTest#tokenAndNestingLimitsFailAsResourcesRatherThanJavaStackOverflow/1 [输入 1]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (read p)",
        "error",
        "restriction",
    );
    check(
        "CallbackDatumReaderTest#tokenAndNestingLimitsFailAsResourcesRatherThanJavaStackOverflow/1 [输入 2]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((0))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (read p)",
        "error",
        "restriction",
    );
    check(
        "CallbackDatumReaderTest#tokenAndNestingLimitsFailAsResourcesRatherThanJavaStackOverflow/1 [输入 3]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#||#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (read p)",
        "error",
        "restriction",
    );
}
#[test]
fn java_0106_callbackdatumreadertest_tokenandnestinglimitsfailasresourcesratherthanjavastackoverflow_2()
 {
    check(
        "CallbackDatumReaderTest#tokenAndNestingLimitsFailAsResourcesRatherThanJavaStackOverflow/2 [输入 1]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (read p)",
        "error_any",
        "",
    );
    check(
        "CallbackDatumReaderTest#tokenAndNestingLimitsFailAsResourcesRatherThanJavaStackOverflow/2 [输入 2]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((((0))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (read p)",
        "error_any",
        "",
    );
    check(
        "CallbackDatumReaderTest#tokenAndNestingLimitsFailAsResourcesRatherThanJavaStackOverflow/2 [输入 3]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define source (open-string-input-port \"#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#||#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#\")) (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) (read p)",
        "error_any",
        "",
    );
}
#[test]
fn java_0107_compilationinspectortest_malformedandcancelledcompilationdonotpoisonfollowinginspections_5()
 {
    check(
        "CompilationInspectorTest#malformedAndCancelledCompilationDoNotPoisonFollowingInspections/5",
        "(+ 40 2)",
        "write",
        "42",
    );
}
#[test]
fn java_0108_complexnumbertest_readeracceptsrectangularimaginarypolarandprecisionforms_1() {
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/1",
        "(import (rnrs)) (list +i -i 1+i 1-i 1/2+3/4i 1e+2-3e-3i #xA+Bi 1.25|53 #e0.5|53 2@0)",
        "write",
        "(0+1i 0-1i 1+1i 1-1i 1/2+3/4i 100.0-0.003i 10+11i 1.25 1/2 2)",
    );
}
#[test]
fn java_0109_complexnumbertest_readeracceptsrectangularimaginarypolarandprecisionforms_2() {
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/2",
        "(import (rnrs)) (list #i1+2i #e1.0+2.0i #e1.0+0i 3.0+0.0i)",
        "write",
        "(1.0+2.0i 1+2i 1 3.0+0.0i)",
    );
}
#[test]
fn java_0110_complexnumbertest_readeracceptsrectangularimaginarypolarandprecisionforms_3() {
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/3",
        "(import (rnrs)) (< (magnitude (- 1@1 (make-polar 1 1))) 1e-14)",
        "write",
        "#t",
    );
}
#[test]
fn java_0111_complexnumbertest_readeracceptsrectangularimaginarypolarandprecisionforms_4() {
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/4 [输入 1]",
        "(import (rnrs)) 2i",
        "error",
        "reader",
    );
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/4 [输入 2]",
        "(import (rnrs)) 1+-2i",
        "error",
        "reader",
    );
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/4 [输入 3]",
        "(import (rnrs)) 1+2ii",
        "error",
        "reader",
    );
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/4 [输入 4]",
        "(import (rnrs)) 1@2@3",
        "error",
        "reader",
    );
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/4 [输入 5]",
        "(import (rnrs)) #e+inf.0i",
        "error",
        "reader",
    );
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/4 [输入 6]",
        "(import (rnrs)) 1.0|",
        "error",
        "reader",
    );
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/4 [输入 7]",
        "(import (rnrs)) 1|abc",
        "error",
        "reader",
    );
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/4 [输入 8]",
        "(import (rnrs)) #b2+1i",
        "error",
        "reader",
    );
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/4 [输入 9]",
        "(import (rnrs)) 1/0+2i",
        "error",
        "reader",
    );
}
#[test]
fn java_0112_complexnumbertest_readeracceptsrectangularimaginarypolarandprecisionforms_5() {
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/5 [输入 1]",
        "(import (rnrs)) 2i",
        "error_any",
        "",
    );
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/5 [输入 2]",
        "(import (rnrs)) 1+-2i",
        "error_any",
        "",
    );
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/5 [输入 3]",
        "(import (rnrs)) 1+2ii",
        "error_any",
        "",
    );
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/5 [输入 4]",
        "(import (rnrs)) 1@2@3",
        "error_any",
        "",
    );
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/5 [输入 5]",
        "(import (rnrs)) #e+inf.0i",
        "error_any",
        "",
    );
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/5 [输入 6]",
        "(import (rnrs)) 1.0|",
        "error_any",
        "",
    );
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/5 [输入 7]",
        "(import (rnrs)) 1|abc",
        "error_any",
        "",
    );
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/5 [输入 8]",
        "(import (rnrs)) #b2+1i",
        "error_any",
        "",
    );
    check(
        "ComplexNumberTest#readerAcceptsRectangularImaginaryPolarAndPrecisionForms/5 [输入 9]",
        "(import (rnrs)) 1/0+2i",
        "error_any",
        "",
    );
}
#[test]
fn java_0113_complexnumbertest_predicatesseparaterealobjectsfromrealvaluedcomplexnumbers_1() {
    check(
        "ComplexNumberTest#predicatesSeparateRealObjectsFromRealValuedComplexNumbers/1",
        "(import (rnrs)) (list (number? 1+2i) (complex? 3) (real? 3.0+0.0i) (real-valued? 3.0+0.0i) (rational? 3.0+0.0i) (rational-valued? 3.0+0.0i) (integer? 3.0+0.0i) (integer-valued? 3.0+0.0i) (exact? 1+2i) (exact? 1.0+2.0i) (inexact? 1.0+2.0i) (zero? 0.0-0.0i) (zero? 1+i))",
        "write",
        "(#t #t #f #t #f #t #f #t #t #f #t #t #f)",
    );
}
#[test]
fn java_0114_complexnumbertest_predicatesseparaterealobjectsfromrealvaluedcomplexnumbers_2() {
    check(
        "ComplexNumberTest#predicatesSeparateRealObjectsFromRealValuedComplexNumbers/2",
        "(import (rnrs)) (list (number? 'x) (real-valued? 'x) (integer-valued? 'x))",
        "write",
        "(#f #f #f)",
    );
}
#[test]
fn java_0115_complexnumbertest_exactarithmeticandpowerspreserverationalcomponents_1() {
    check(
        "ComplexNumberTest#exactArithmeticAndPowersPreserveRationalComponents/1",
        "(import (rnrs)) (list (+ 1+2i 3+4i) (- 1+2i 3+4i) (* 1+2i 3+4i) (/ 1+2i 3+4i) (* +i +i) (* 2 (expt +i 3)) (expt 0+2i -2))",
        "write",
        "(4+6i -2-2i -5+10i 11/25+2/25i -1 0-2i -1/4)",
    );
}
#[test]
fn java_0116_complexnumbertest_exactarithmeticandpowerspreserverationalcomponents_2() {
    check(
        "ComplexNumberTest#exactArithmeticAndPowersPreserveRationalComponents/2",
        "(import (rnrs)) (list (exact 1.0+2.0i) (inexact 1+2i) (exact 0.5+0.25i) (inexact 1/2+1/4i))",
        "write",
        "(1+2i 1.0+2.0i 1/2+1/4i 0.5+0.25i)",
    );
}
#[test]
fn java_0117_complexnumbertest_exactarithmeticandpowerspreserverationalcomponents_3() {
    check(
        "ComplexNumberTest#exactArithmeticAndPowersPreserveRationalComponents/3",
        "(import (rnrs)) (= (expt 1+i 10) (* (expt 1+i 5) (expt 1+i 5)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0118_complexnumbertest_equalityandhashesusebothcomponentsandnumericexactness_1() {
    check(
        "ComplexNumberTest#equalityAndHashesUseBothComponentsAndNumericExactness/1",
        "(import (rnrs)) (define h (make-hashtable equal-hash equal?)) (define v (make-eqv-hashtable)) (hashtable-set! h 1+2i 'equal) (hashtable-set! v 1+2i 'exact) (hashtable-set! v 1.0+2.0i 'inexact) (list (= 1+2i 1.0+2.0i) (= 3 3.0+0.0i) (= 1+nan.0i 1+nan.0i) (eqv? 1+2i (make-rectangular 1 2)) (eqv? 1+2i 1.0+2.0i) (hashtable-ref h (make-rectangular 1 2) #f) (hashtable-ref v 1+2i #f) (hashtable-ref v 1.0+2.0i #f))",
        "write",
        "(#t #t #f #t #f equal exact inexact)",
    );
}
#[test]
fn java_0119_complexnumbertest_constructorspartsandmagnitudepreserveexactness_1() {
    check(
        "ComplexNumberTest#constructorsPartsAndMagnitudePreserveExactness/1",
        "(import (rnrs)) (list (make-rectangular 1/2 3/4) (magnitude 3+4i) (sqrt -4) (real-part 1+2i) (imag-part 1+2i) (< 3.14 (angle -1) 3.15))",
        "write",
        "(1/2+3/4i 5 0+2i 1 2 #t)",
    );
}
#[test]
fn java_0120_complexnumbertest_constructorspartsandmagnitudepreserveexactness_2() {
    check(
        "ComplexNumberTest#constructorsPartsAndMagnitudePreserveExactness/2",
        "(import (rnrs)) (= (make-polar 2 0) 2)",
        "write",
        "#t",
    );
}
#[test]
fn java_0121_complexnumbertest_inexactcomplexdivisionavoidsoverflowofintermediatesquares_1() {
    check(
        "ComplexNumberTest#inexactComplexDivisionAvoidsOverflowOfIntermediateSquares/1",
        "(import (rnrs)) (< (magnitude (- (/ 1e308+1e308i 1e308+1e308i) 1)) 1e-14)",
        "write",
        "#t",
    );
}
#[test]
fn java_0122_complexnumbertest_inexactcomplexdivisionavoidsoverflowofintermediatesquares_2() {
    check(
        "ComplexNumberTest#inexactComplexDivisionAvoidsOverflowOfIntermediateSquares/2",
        "(import (rnrs)) (< (magnitude (- (/ 1e-308+1e-308i 1e-308+1e-308i) 1)) 1e-14)",
        "write",
        "#t",
    );
}
#[test]
fn java_0123_complexnumbertest_elementaryfunctionsuseprincipalbranchesandstablelibraryalgorithms_1()
{
    check(
        "ComplexNumberTest#elementaryFunctionsUsePrincipalBranchesAndStableLibraryAlgorithms/1",
        "(import (rnrs)) (and (< (magnitude (- (exp (log 1+2i)) 1+2i)) 1e-12) (< (magnitude (- (* (sqrt 1+2i) (sqrt 1+2i)) 1+2i)) 1e-12) (< (magnitude (- (sin (asin 0.3+0.2i)) 0.3+0.2i)) 1e-12) (< (magnitude (- (cos (acos 0.3+0.2i)) 0.3+0.2i)) 1e-12) (< (magnitude (- (tan (atan 0.3+0.2i)) 0.3+0.2i)) 1e-12))",
        "write",
        "#t",
    );
}
#[test]
fn java_0124_complexnumbertest_elementaryfunctionsuseprincipalbranchesandstablelibraryalgorithms_2()
{
    check(
        "ComplexNumberTest#elementaryFunctionsUsePrincipalBranchesAndStableLibraryAlgorithms/2",
        "(import (rnrs)) (and (< (magnitude (- (log -1) (make-rectangular 0 (angle -1)))) 1e-12) (< (magnitude (- (expt -1 0.5) +i)) 1e-12) (< (magnitude (- (log -4 -2) 2)) 2))",
        "write",
        "#t",
    );
}
#[test]
fn java_0125_complexnumbertest_stringconversionsroundtripnumbersandrejectnonnumericinput_1() {
    check(
        "ComplexNumberTest#stringConversionsRoundTripNumbersAndRejectNonNumericInput/1",
        "(import (rnrs)) (list (= (string->number (number->string 1/2+3/4i)) 1/2+3/4i) (eqv? (string->number (number->string -0.0-0.0i)) -0.0-0.0i) (= (string->number (number->string 1e200+1e-200i 10 53)) 1e200+1e-200i) (= (string->number (number->string 1/2+3/4i 2) 2) 1/2+3/4i) (not (string->number \"(1 2)\")) (number->string -255 16) (number->string 1/2+3/4i 2) (string->number \"ff\" 16))",
        "write",
        "(#t #t #t #t #t \"-ff\" \"1/10+11/100i\" 255)",
    );
}
#[test]
fn java_0126_complexnumbertest_stringconversionsroundtripnumbersandrejectnonnumericinput_2() {
    check(
        "ComplexNumberTest#stringConversionsRoundTripNumbersAndRejectNonNumericInput/2 [输入 1]",
        "(import (rnrs)) (string->number \"x\")",
        "write",
        "#f",
    );
    check(
        "ComplexNumberTest#stringConversionsRoundTripNumbersAndRejectNonNumericInput/2 [输入 2]",
        "(import (rnrs)) (string->number \"2i\")",
        "write",
        "#f",
    );
    check(
        "ComplexNumberTest#stringConversionsRoundTripNumbersAndRejectNonNumericInput/2 [输入 3]",
        "(import (rnrs)) (string->number \"1/0\")",
        "write",
        "#f",
    );
    check(
        "ComplexNumberTest#stringConversionsRoundTripNumbersAndRejectNonNumericInput/2 [输入 4]",
        "(import (rnrs)) (string->number \"1 2\")",
        "write",
        "#f",
    );
    check(
        "ComplexNumberTest#stringConversionsRoundTripNumbersAndRejectNonNumericInput/2 [输入 5]",
        "(import (rnrs)) (string->number \" 1\")",
        "write",
        "#f",
    );
    check(
        "ComplexNumberTest#stringConversionsRoundTripNumbersAndRejectNonNumericInput/2 [输入 6]",
        "(import (rnrs)) (string->number \"1#e\")",
        "write",
        "#f",
    );
    check(
        "ComplexNumberTest#stringConversionsRoundTripNumbersAndRejectNonNumericInput/2 [输入 7]",
        "(import (rnrs)) (string->number \"#e#e1\")",
        "write",
        "#f",
    );
    check(
        "ComplexNumberTest#stringConversionsRoundTripNumbersAndRejectNonNumericInput/2 [输入 8]",
        "(import (rnrs)) (string->number \"1+-2i\")",
        "write",
        "#f",
    );
    check(
        "ComplexNumberTest#stringConversionsRoundTripNumbersAndRejectNonNumericInput/2 [输入 9]",
        "(import (rnrs)) (string->number \"1/\")",
        "write",
        "#f",
    );
    check(
        "ComplexNumberTest#stringConversionsRoundTripNumbersAndRejectNonNumericInput/2 [输入 10]",
        "(import (rnrs)) (string->number \"1|x\")",
        "write",
        "#f",
    );
    check(
        "ComplexNumberTest#stringConversionsRoundTripNumbersAndRejectNonNumericInput/2 [输入 11]",
        "(import (rnrs)) (string->number \"\")",
        "write",
        "#f",
    );
}
#[test]
fn java_0127_complexnumbertest_nonrealargumentsarerejectedatrealonlyboundaries_1() {
    check(
        "ComplexNumberTest#nonRealArgumentsAreRejectedAtRealOnlyBoundaries/1 [输入 1]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (< 1+i 2))",
        "write",
        "#t",
    );
    check(
        "ComplexNumberTest#nonRealArgumentsAreRejectedAtRealOnlyBoundaries/1 [输入 2]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (positive? 1+i))",
        "write",
        "#t",
    );
    check(
        "ComplexNumberTest#nonRealArgumentsAreRejectedAtRealOnlyBoundaries/1 [输入 3]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (abs 1+i))",
        "write",
        "#t",
    );
    check(
        "ComplexNumberTest#nonRealArgumentsAreRejectedAtRealOnlyBoundaries/1 [输入 4]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (round 1+i))",
        "write",
        "#t",
    );
    check(
        "ComplexNumberTest#nonRealArgumentsAreRejectedAtRealOnlyBoundaries/1 [输入 5]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (real->flonum 1+i))",
        "write",
        "#t",
    );
    check(
        "ComplexNumberTest#nonRealArgumentsAreRejectedAtRealOnlyBoundaries/1 [输入 6]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (make-rectangular 1+i 2))",
        "write",
        "#t",
    );
    check(
        "ComplexNumberTest#nonRealArgumentsAreRejectedAtRealOnlyBoundaries/1 [输入 7]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (make-polar 1 1+i))",
        "write",
        "#t",
    );
    check(
        "ComplexNumberTest#nonRealArgumentsAreRejectedAtRealOnlyBoundaries/1 [输入 8]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (atan 1+i 2))",
        "write",
        "#t",
    );
    check(
        "ComplexNumberTest#nonRealArgumentsAreRejectedAtRealOnlyBoundaries/1 [输入 9]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (number->string 1.0 16 1))",
        "write",
        "#t",
    );
    check(
        "ComplexNumberTest#nonRealArgumentsAreRejectedAtRealOnlyBoundaries/1 [输入 10]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (string->number \"10\" 3))",
        "write",
        "#t",
    );
    check(
        "ComplexNumberTest#nonRealArgumentsAreRejectedAtRealOnlyBoundaries/1 [输入 11]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (exact +inf.0+1.0i))",
        "write",
        "#t",
    );
}
#[test]
fn java_0128_conditioncontracttest_componentsflattenwithoutcopyingorreorderingsimpleconditions_1() {
    check(
        "ConditionContractTest#componentsFlattenWithoutCopyingOrReorderingSimpleConditions/1",
        "(import (rnrs) (rnrs eval)) (define a (make-message-condition \"a\")) (define b (make-error)) (define c (condition (condition) (condition a b) a)) (define parts (simple-conditions c)) (list (eq? a (car parts)) (eq? b (cadr parts)) (eq? a (caddr parts)) (condition? (condition)) ((condition-predicate (record-type-descriptor &condition)) (condition)))",
        "write",
        "(#t #t #t #t #f)",
    );
}
#[test]
fn java_0129_conditioncontracttest_componentsflattenwithoutcopyingorreorderingsimpleconditions_2() {
    check(
        "ConditionContractTest#componentsFlattenWithoutCopyingOrReorderingSimpleConditions/2",
        "(import (rnrs) (rnrs eval)) (define c (condition)) (list (null? (simple-conditions c)) (record? c) (record? (condition (make-error) (make-warning))) (condition? 'not-a-condition))",
        "write",
        "(#t #f #f #f)",
    );
}
#[test]
fn java_0130_conditioncontracttest_opaqueconditionsubtypesremainconditionsandcanbeinspectedbytheirownoperations_1()
 {
    check(
        "ConditionContractTest#opaqueConditionSubtypesRemainConditionsAndCanBeInspectedByTheirOwnOperations/1",
        "(import (rnrs) (rnrs eval)) (define-record-type (&hidden make-hidden hidden?) (parent &condition) (opaque #t) (fields (immutable x hidden-x))) (define r (make-hidden 42)) (define c (condition (make-warning) r)) (list (record? r) (condition? r) ((condition-predicate (record-type-descriptor &hidden)) c) ((condition-accessor (record-type-descriptor &hidden) hidden-x) c) (eq? r (car (simple-conditions r))))",
        "write",
        "(#f #t #t 42 #t)",
    );
}
#[test]
fn java_0131_conditioncontracttest_inheritedduplicatefieldsremainimmutableandselectthefirstmatchingcomponent_1()
 {
    check(
        "ConditionContractTest#inheritedDuplicateFieldsRemainImmutableAndSelectTheFirstMatchingComponent/1",
        "(import (rnrs) (rnrs eval)) (define-condition-type &a &condition make-a a? (x a-x)) (define-condition-type &b &a make-b b? (x b-x)) (define-condition-type &c &b make-c c? (x c-x)) (define c (condition (make-b 1 2) (make-c 3 4 5))) (list (a-x c) (b-x c) (c-x c) (record-field-mutable? (record-type-descriptor &c) 0) (record-type-sealed? (record-type-descriptor &c)) (record-type-opaque? (record-type-descriptor &c)))",
        "write",
        "(1 2 5 #f #f #f)",
    );
}
#[test]
fn java_0132_conditioncontracttest_conditionoperationdomainsraiseassertionswithoutcallinganaccessoronmissingcomponents_1()
 {
    check(
        "ConditionContractTest#conditionOperationDomainsRaiseAssertionsWithoutCallingAnAccessorOnMissingComponents/1 [输入 1]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) (condition 1) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#conditionOperationDomainsRaiseAssertionsWithoutCallingAnAccessorOnMissingComponents/1 [输入 2]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) (condition (make-error) #f) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#conditionOperationDomainsRaiseAssertionsWithoutCallingAnAccessorOnMissingComponents/1 [输入 3]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) (simple-conditions 'x) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#conditionOperationDomainsRaiseAssertionsWithoutCallingAnAccessorOnMissingComponents/1 [输入 4]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) (condition-predicate 1) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#conditionOperationDomainsRaiseAssertionsWithoutCallingAnAccessorOnMissingComponents/1 [输入 5]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) (condition-predicate (make-record-type-descriptor 'x #f #f #f #f '#())) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#conditionOperationDomainsRaiseAssertionsWithoutCallingAnAccessorOnMissingComponents/1 [输入 6]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) (condition-accessor 1 values) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#conditionOperationDomainsRaiseAssertionsWithoutCallingAnAccessorOnMissingComponents/1 [输入 7]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) (condition-accessor (record-type-descriptor &message) 0) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#conditionOperationDomainsRaiseAssertionsWithoutCallingAnAccessorOnMissingComponents/1 [输入 8]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) ((condition-accessor (record-type-descriptor &message) values) (make-error)) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#conditionOperationDomainsRaiseAssertionsWithoutCallingAnAccessorOnMissingComponents/1 [输入 9]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) (condition-message (condition)) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#conditionOperationDomainsRaiseAssertionsWithoutCallingAnAccessorOnMissingComponents/1 [输入 10]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) ((condition-predicate (record-type-descriptor &message))) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0133_conditioncontracttest_conditionoperationdomainsraiseassertionswithoutcallinganaccessoronmissingcomponents_2()
 {
    check(
        "ConditionContractTest#conditionOperationDomainsRaiseAssertionsWithoutCallingAnAccessorOnMissingComponents/2",
        "(import (rnrs) (rnrs eval)) (define calls 0) (define access (condition-accessor (record-type-descriptor &message) (lambda (r) (set! calls (+ calls 1)) 1))) (list (guard (c ((assertion-violation? c) #t)) (access (make-error))) calls)",
        "write",
        "(#t 0)",
    );
}
#[test]
fn java_0134_conditioncontracttest_conditionsyntaxrequiresidentifiersanddistinctgeneratedbindings_1()
 {
    check(
        "ConditionContractTest#conditionSyntaxRequiresIdentifiersAndDistinctGeneratedBindings/1 [输入 1]",
        "(import (rnrs) (rnrs eval)) (guard (c ((syntax-violation? c) #t) (else #f)) (eval '(let () (define-condition-type 1 &condition make-t t?) #t) (environment '(rnrs))) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#conditionSyntaxRequiresIdentifiersAndDistinctGeneratedBindings/1 [输入 2]",
        "(import (rnrs) (rnrs eval)) (guard (c ((syntax-violation? c) #t) (else #f)) (eval '(let () (define-condition-type &t 1 make-t t?) #t) (environment '(rnrs))) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#conditionSyntaxRequiresIdentifiersAndDistinctGeneratedBindings/1 [输入 3]",
        "(import (rnrs) (rnrs eval)) (guard (c ((syntax-violation? c) #t) (else #f)) (eval '(let () (define-condition-type &t &condition 1 t?) #t) (environment '(rnrs))) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#conditionSyntaxRequiresIdentifiersAndDistinctGeneratedBindings/1 [输入 4]",
        "(import (rnrs) (rnrs eval)) (guard (c ((syntax-violation? c) #t) (else #f)) (eval '(let () (define-condition-type &t &condition make-t 1) #t) (environment '(rnrs))) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#conditionSyntaxRequiresIdentifiersAndDistinctGeneratedBindings/1 [输入 5]",
        "(import (rnrs) (rnrs eval)) (guard (c ((syntax-violation? c) #t) (else #f)) (eval '(let () (define-condition-type &t &condition make-t t? (1 get)) #t) (environment '(rnrs))) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#conditionSyntaxRequiresIdentifiersAndDistinctGeneratedBindings/1 [输入 6]",
        "(import (rnrs) (rnrs eval)) (guard (c ((syntax-violation? c) #t) (else #f)) (eval '(let () (define-condition-type &t &condition make-t t? (x 1)) #t) (environment '(rnrs))) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#conditionSyntaxRequiresIdentifiersAndDistinctGeneratedBindings/1 [输入 7]",
        "(import (rnrs) (rnrs eval)) (guard (c ((syntax-violation? c) #t) (else #f)) (eval '(let () (define-condition-type &t &condition make-t t? (x get extra)) #t) (environment '(rnrs))) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#conditionSyntaxRequiresIdentifiersAndDistinctGeneratedBindings/1 [输入 8]",
        "(import (rnrs) (rnrs eval)) (guard (c ((syntax-violation? c) #t) (else #f)) (eval '(let () (define-condition-type &t &condition make-t t? (x . get)) #t) (environment '(rnrs))) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#conditionSyntaxRequiresIdentifiersAndDistinctGeneratedBindings/1 [输入 9]",
        "(import (rnrs) (rnrs eval)) (guard (c ((syntax-violation? c) #t) (else #f)) (eval '(let () (define-condition-type &t &condition same same) #t) (environment '(rnrs))) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#conditionSyntaxRequiresIdentifiersAndDistinctGeneratedBindings/1 [输入 10]",
        "(import (rnrs) (rnrs eval)) (guard (c ((syntax-violation? c) #t) (else #f)) (eval '(let () (define-condition-type &t &condition make-t t? (x get) (y get)) #t) (environment '(rnrs))) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0135_conditioncontracttest_conditionsyntaxrequiresidentifiersanddistinctgeneratedbindings_2()
 {
    check(
        "ConditionContractTest#conditionSyntaxRequiresIdentifiersAndDistinctGeneratedBindings/2",
        "(import (rnrs) (rnrs eval)) (define-condition-type &t &condition make-t t? (same first) (same second)) (define c (make-t 1 2)) (list (first c) (second c))",
        "write",
        "(1 2)",
    );
}
#[test]
fn java_0136_conditioncontracttest_standardconditionconstructorscheckallrequiredfieldcounts_1() {
    check(
        "ConditionContractTest#standardConditionConstructorsCheckAllRequiredFieldCounts/1",
        "(import (rnrs) (rnrs eval)) (define groups (list (cons 0 (list make-warning make-serious-condition make-error make-violation make-assertion-violation make-non-continuable-violation make-implementation-restriction-violation make-lexical-violation make-no-infinities-violation make-no-nans-violation make-undefined-violation make-i/o-error make-i/o-read-error make-i/o-write-error)) (cons 1 (list make-message-condition make-irritants-condition make-who-condition make-i/o-invalid-position-error make-i/o-filename-error make-i/o-file-protection-error make-i/o-file-is-read-only-error make-i/o-file-already-exists-error make-i/o-file-does-not-exist-error make-i/o-port-error make-i/o-decoding-error)) (cons 2 (list make-syntax-violation make-i/o-encoding-error)))) (define (args n) (if (= n 0) '() (cons #f (args (- n 1))))) (for-all (lambda (group) (for-all (lambda (p) (for-all (lambda (n) (guard (c ((assertion-violation? c) #t) (else #f)) (apply p (args n)) #f)) (if (= (car group) 0) '(1) (list (- (car group) 1) (+ (car group) 1))))) (cdr group))) groups)",
        "write",
        "#t",
    );
}
#[test]
fn java_0137_conditioncontracttest_conditionfieldsretainpayloadidentitywithoutinventingextramessagedomains_1()
 {
    check(
        "ConditionContractTest#conditionFieldsRetainPayloadIdentityWithoutInventingExtraMessageDomains/1",
        "(import (rnrs) (rnrs eval)) (define p (list 'payload)) (list (eq? p (condition-message (make-message-condition p))) (eq? p (condition-irritants (make-irritants-condition p))) (eq? p (syntax-violation-form (make-syntax-violation p #f))) (eq? p (syntax-violation-subform (make-syntax-violation #f p))))",
        "write",
        "(#t #t #t #t)",
    );
}
#[test]
fn java_0138_conditioncontracttest_accessorsresumemultipletimesthroughcapturedcontinuations_1() {
    check(
        "ConditionContractTest#accessorsResumeMultipleTimesThroughCapturedContinuations/1",
        "(import (rnrs) (rnrs eval)) (let ((saved #f) (phase 0) (seen '())) (let ((access (condition-accessor (record-type-descriptor &message) (lambda (r) (call/cc (lambda (k) (set! saved k) (condition-message r))))))) (let ((v (access (make-message-condition \"first\")))) (set! seen (cons v seen)) (if (= phase 0) (begin (set! phase 1) (saved \"second\")) (reverse seen)))))",
        "write",
        "(\"first\" \"second\")",
    );
}
#[test]
fn java_0139_conditioncontracttest_continuablehandlersusetheprevioushandlerthenreinstallthemselves_1()
 {
    check(
        "ConditionContractTest#continuableHandlersUseThePreviousHandlerThenReinstallThemselves/1",
        "(import (rnrs) (rnrs eval)) (define events '()) (define (note x) (set! events (cons x events))) (define answer (with-exception-handler (lambda (x) (note (list 'outer x)) (+ x 10)) (lambda () (with-exception-handler (lambda (x) (note (list 'inner x)) (+ 100 (raise-continuable x))) (lambda () (let* ((a (raise-continuable 1)) (b (raise-continuable 2))) (list a b))))))) (list answer (reverse events))",
        "write",
        "((111 112) ((inner 1) (outer 1) (inner 2) (outer 2)))",
    );
}
#[test]
fn java_0140_conditioncontracttest_noncontinuablehandlerreturnraisesforeveryreturnvaluecount_1() {
    check(
        "ConditionContractTest#noncontinuableHandlerReturnRaisesForEveryReturnValueCount/1 [输入 1]",
        "(import (rnrs) (rnrs eval)) (call/cc (lambda (escape) (with-exception-handler (lambda (c) (escape (non-continuable-violation? c))) (lambda () (with-exception-handler (lambda (c) (values)) (lambda () (raise 'x)))))))",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#noncontinuableHandlerReturnRaisesForEveryReturnValueCount/1 [输入 2]",
        "(import (rnrs) (rnrs eval)) (call/cc (lambda (escape) (with-exception-handler (lambda (c) (escape (non-continuable-violation? c))) (lambda () (with-exception-handler (lambda (c) 1) (lambda () (raise 'x)))))))",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#noncontinuableHandlerReturnRaisesForEveryReturnValueCount/1 [输入 3]",
        "(import (rnrs) (rnrs eval)) (call/cc (lambda (escape) (with-exception-handler (lambda (c) (escape (non-continuable-violation? c))) (lambda () (with-exception-handler (lambda (c) (values 1 2 3)) (lambda () (raise 'x)))))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0141_conditioncontracttest_reenteringahandlercontinuationreinstallsitsoriginalhandleronreturn_1()
 {
    check(
        "ConditionContractTest#reenteringAHandlerContinuationReinstallsItsOriginalHandlerOnReturn/1",
        "(import (rnrs) (rnrs eval)) (let ((saved #f) (phase 0) (seen '())) (let ((answer (with-exception-handler (lambda (x) (call/cc (lambda (k) (set! saved k) (+ x 1)))) (lambda () (+ (raise-continuable 1) (raise-continuable 10)))))) (set! seen (cons answer seen)) (if (= phase 0) (begin (set! phase 1) (saved 100)) (reverse seen))))",
        "write",
        "(13 102)",
    );
}
#[test]
fn java_0142_conditioncontracttest_guardtestsandreceiversusetheouterdynamicenvironment_1() {
    check(
        "ConditionContractTest#guardTestsAndReceiversUseTheOuterDynamicEnvironment/1",
        "(import (rnrs) (rnrs eval)) (define events '()) (define (note x) (set! events (cons x events))) (define answer (with-exception-handler (lambda (x) (note 'outer) 40) (lambda () (guard (c ((begin (note 'test) #t) => (lambda (x) (+ 2 (raise-continuable 'clause))))) (dynamic-wind (lambda () (note 'before)) (lambda () (raise 'body)) (lambda () (note 'after))))))) (list answer (reverse events))",
        "write",
        "(42 (before after test outer))",
    );
}
#[test]
fn java_0143_conditioncontracttest_guardreraisescontinuableobjectsintheoriginalwindenvironment_1() {
    check(
        "ConditionContractTest#guardReraisesContinuableObjectsInTheOriginalWindEnvironment/1",
        "(import (rnrs) (rnrs eval)) (define events '()) (define (note x) (set! events (cons x events))) (define answer (call/cc (lambda (escape) (with-exception-handler (lambda (x) (note 'outer) (escape x)) (lambda () (guard (c ((pair? c) 0)) (dynamic-wind (lambda () (note 'before)) (lambda () (raise-continuable 42)) (lambda () (note 'after))))))))) (list answer (reverse events))",
        "write",
        "(42 (before after before outer after))",
    );
}
#[test]
fn java_0144_conditioncontracttest_guardsupportszerovaluesandtailrecursioninhandlerclauses_1() {
    check(
        "ConditionContractTest#guardSupportsZeroValuesAndTailRecursionInHandlerClauses/1",
        "(import (rnrs) (rnrs eval)) (list (call-with-values (lambda () (guard (c (else 9)) (values))) list) (let loop ((n 20000)) (guard (c ((number? c) (if (= c 0) 42 (loop (- c 1))))) (raise n))))",
        "write",
        "(() 42)",
    );
}
#[test]
fn java_0145_conditioncontracttest_handlerandthunkarityfailuresreachtheinstalledorprevioushandler_1()
 {
    check(
        "ConditionContractTest#handlerAndThunkArityFailuresReachTheInstalledOrPreviousHandler/1 [输入 1]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) (with-exception-handler (lambda () 1) (lambda () (raise 1))) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#handlerAndThunkArityFailuresReachTheInstalledOrPreviousHandler/1 [输入 2]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) (with-exception-handler (lambda () 1) (lambda () (raise-continuable 1))) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#handlerAndThunkArityFailuresReachTheInstalledOrPreviousHandler/1 [输入 3]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) (with-exception-handler (lambda (c) (raise c)) (lambda (x) x)) #f)",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#handlerAndThunkArityFailuresReachTheInstalledOrPreviousHandler/1 [输入 4]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) (with-exception-handler 1 (lambda () 2)) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0146_conditioncontracttest_handlerandthunkarityfailuresreachtheinstalledorprevioushandler_2()
 {
    check(
        "ConditionContractTest#handlerAndThunkArityFailuresReachTheInstalledOrPreviousHandler/2",
        "(import (rnrs) (rnrs eval)) (guard (c ((non-continuable-violation? c) #t) (else #f)) (with-exception-handler values (lambda (x) x)) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0147_conditioncontracttest_errorandassertionconstructexpectedcompoundfieldsandvalidatedomains_1()
 {
    check(
        "ConditionContractTest#errorAndAssertionConstructExpectedCompoundFieldsAndValidateDomains/1",
        "(import (rnrs) (rnrs eval)) (define (inspect thunk) (guard (c (else (list (error? c) (assertion-violation? c) (condition-message c) (condition-irritants c) (who-condition? c) (if (who-condition? c) (condition-who c) #f)))) (thunk))) (list (inspect (lambda () (error #f \"bad\" 1 2))) (inspect (lambda () (assertion-violation 'source \"no\" 'x))))",
        "write",
        "((#t #f \"bad\" (1 2) #f #f) (#f #t \"no\" (x) #t source))",
    );
}
#[test]
fn java_0148_conditioncontracttest_errorandassertionconstructexpectedcompoundfieldsandvalidatedomains_2()
 {
    check(
        "ConditionContractTest#errorAndAssertionConstructExpectedCompoundFieldsAndValidateDomains/2 [输入 1]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) (error 1 \"x\"))",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#errorAndAssertionConstructExpectedCompoundFieldsAndValidateDomains/2 [输入 2]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) (error 'x 1))",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#errorAndAssertionConstructExpectedCompoundFieldsAndValidateDomains/2 [输入 3]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) (assertion-violation #t \"x\"))",
        "write",
        "#t",
    );
    check(
        "ConditionContractTest#errorAndAssertionConstructExpectedCompoundFieldsAndValidateDomains/2 [输入 4]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) (assertion-violation #f 'not-string))",
        "write",
        "#t",
    );
}
#[test]
fn java_0149_conditioncontracttest_exportedconditionmacroskeephygieneacrossrenamingandeval_1() {
    check(
        "ConditionContractTest#exportedConditionMacrosKeepHygieneAcrossRenamingAndEval/1",
        "(library (condition build) (export build) (import (rnrs)) (define-syntax build (syntax-rules () ((_ n) (let () (define-condition-type &custom &error make-custom custom? (x custom-x)) (define c (condition (make-custom n) (make-custom 99))) (list (custom? c) (custom-x c) (error? c)))))))\n(import (rnrs) (rnrs eval) (rename (condition build) (build make))) (list (let ((make-custom 0) (custom? 0) (custom-x 0)) (make 42)) (eval '(build 43) (environment '(rnrs) '(condition build))))",
        "write",
        "((#t 42 #t) (#t 43 #t))",
    );
}
#[test]
fn java_0150_controldepthtest_nontailcallscanexceedtheformerfixedcontrollimit_1() {
    check(
        "ControlDepthTest#nonTailCallsCanExceedTheFormerFixedControlLimit/1",
        "(import (rnrs)) (let loop ((n 12000)) (if (zero? n) 0 (+ 1 (loop (- n 1)))))",
        "write",
        "12000",
    );
}
#[test]
fn java_0151_controldepthtest_deeplynestedhandlersrestoretheirparentsandpermitcontinuablereturn_1()
{
    check(
        "ControlDepthTest#deeplyNestedHandlersRestoreTheirParentsAndPermitContinuableReturn/1",
        "(import (rnrs)) (let loop ((n 5000)) (if (zero? n) (raise-continuable 42) (with-exception-handler (lambda (c) c) (lambda () (loop (- n 1))))))",
        "write",
        "42",
    );
}
#[test]
fn java_0152_controldepthtest_deepwindscopesexecuteeverybeforeandafterexactlyonce_1() {
    check(
        "ControlDepthTest#deepWindScopesExecuteEveryBeforeAndAfterExactlyOnce/1",
        "(import (rnrs)) (let ((entered 0) (left 0)) (let loop ((n 5000)) (unless (zero? n) (dynamic-wind (lambda () (set! entered (+ entered 1))) (lambda () (loop (- n 1))) (lambda () (set! left (+ left 1)))))) (list entered left))",
        "write",
        "(5000 5000)",
    );
}
#[test]
fn java_0153_controldepthtest_deepvaluereceiverskeepbothvalues_1() {
    check(
        "ControlDepthTest#deepValueReceiversKeepBothValues/1",
        "(import (rnrs)) (call-with-values (lambda () (let loop ((n 5000)) (if (zero? n) (values 20 22) (call-with-values (lambda () (loop (- n 1))) values)))) +)",
        "write",
        "42",
    );
}
#[test]
fn java_0154_controldepthtest_adeepcontinuationcanrestoreallsavedcallers_1() {
    check(
        "ControlDepthTest#aDeepContinuationCanRestoreAllSavedCallers/1",
        "(import (rnrs)) (let ((saved #f) (again #t)) (let ((answer (let loop ((n 5000)) (if (zero? n) (call/cc (lambda (k) (set! saved k) 0)) (+ 1 (loop (- n 1))))))) (if again (begin (set! again #f) (saved 42)) answer)))",
        "write",
        "5042",
    );
}
#[test]
fn java_0155_controldepthtest_alanguagefailureatdepthstillreachestheinstalledhandler_1() {
    check(
        "ControlDepthTest#aLanguageFailureAtDepthStillReachesTheInstalledHandler/1",
        "(import (rnrs)) (guard (c ((assertion-violation? c) 42)) (let loop ((n 5000)) (if (zero? n) (car 1) (+ 1 (loop (- n 1))))))",
        "write",
        "42",
    );
}
#[test]
fn java_0156_controldepthtest_propertailcallskeepconstantactivecallerdepth_1() {
    check(
        "ControlDepthTest#properTailCallsKeepConstantActiveCallerDepth/1",
        "(import (rnrs)) (let loop ((n 100000) (sum 0)) (if (zero? n) sum (loop (- n 1) (+ sum n))))",
        "write",
        "5000050000",
    );
}
#[test]
fn java_0157_coresyntaxcontrolcontracttest_dynamicwinddoesnotinspectthunkorafterwhenbeforeescapes_1()
 {
    check(
        "CoreSyntaxControlContractTest#dynamicWindDoesNotInspectThunkOrAfterWhenBeforeEscapes/1 [输入 1]",
        "(import (for (rnrs) run expand) (rnrs eval)) (call/cc (lambda (escape) (dynamic-wind (lambda () (escape 42)) #f #f)))",
        "write",
        "42",
    );
    check(
        "CoreSyntaxControlContractTest#dynamicWindDoesNotInspectThunkOrAfterWhenBeforeEscapes/1 [输入 2]",
        "(import (for (rnrs) run expand) (rnrs eval)) (call/cc (lambda (escape) (dynamic-wind (lambda () (escape 42)) #f (lambda (x) x))))",
        "write",
        "42",
    );
    check(
        "CoreSyntaxControlContractTest#dynamicWindDoesNotInspectThunkOrAfterWhenBeforeEscapes/1 [输入 3]",
        "(import (for (rnrs) run expand) (rnrs eval)) (call/cc (lambda (escape) (dynamic-wind (lambda () (escape 42)) #f values)))",
        "write",
        "42",
    );
    check(
        "CoreSyntaxControlContractTest#dynamicWindDoesNotInspectThunkOrAfterWhenBeforeEscapes/1 [输入 4]",
        "(import (for (rnrs) run expand) (rnrs eval)) (call/cc (lambda (escape) (dynamic-wind (lambda () (escape 42)) (lambda (x) x) #f)))",
        "write",
        "42",
    );
    check(
        "CoreSyntaxControlContractTest#dynamicWindDoesNotInspectThunkOrAfterWhenBeforeEscapes/1 [输入 5]",
        "(import (for (rnrs) run expand) (rnrs eval)) (call/cc (lambda (escape) (dynamic-wind (lambda () (escape 42)) (lambda (x) x) (lambda (x) x))))",
        "write",
        "42",
    );
    check(
        "CoreSyntaxControlContractTest#dynamicWindDoesNotInspectThunkOrAfterWhenBeforeEscapes/1 [输入 6]",
        "(import (for (rnrs) run expand) (rnrs eval)) (call/cc (lambda (escape) (dynamic-wind (lambda () (escape 42)) (lambda (x) x) values)))",
        "write",
        "42",
    );
    check(
        "CoreSyntaxControlContractTest#dynamicWindDoesNotInspectThunkOrAfterWhenBeforeEscapes/1 [输入 7]",
        "(import (for (rnrs) run expand) (rnrs eval)) (call/cc (lambda (escape) (dynamic-wind (lambda () (escape 42)) values #f)))",
        "write",
        "42",
    );
    check(
        "CoreSyntaxControlContractTest#dynamicWindDoesNotInspectThunkOrAfterWhenBeforeEscapes/1 [输入 8]",
        "(import (for (rnrs) run expand) (rnrs eval)) (call/cc (lambda (escape) (dynamic-wind (lambda () (escape 42)) values (lambda (x) x))))",
        "write",
        "42",
    );
    check(
        "CoreSyntaxControlContractTest#dynamicWindDoesNotInspectThunkOrAfterWhenBeforeEscapes/1 [输入 9]",
        "(import (for (rnrs) run expand) (rnrs eval)) (call/cc (lambda (escape) (dynamic-wind (lambda () (escape 42)) values values)))",
        "write",
        "42",
    );
}
#[test]
fn java_0158_coresyntaxcontrolcontracttest_dynamicwindchecksdelayedcallsanddoesnotenteranonexistentthunk_1()
 {
    check(
        "CoreSyntaxControlContractTest#dynamicWindChecksDelayedCallsAndDoesNotEnterANonexistentThunk/1",
        "(import (for (rnrs) run expand) (rnrs eval)) (define events '()) (guard (c ((assertion-violation? c) (reverse events))) (dynamic-wind (lambda () (set! events (cons 'before events))) #f (lambda () (set! events (cons 'after events)))))",
        "write",
        "(before)",
    );
}
#[test]
fn java_0159_coresyntaxcontrolcontracttest_dynamicwindchecksdelayedcallsanddoesnotenteranonexistentthunk_2()
 {
    check(
        "CoreSyntaxControlContractTest#dynamicWindChecksDelayedCallsAndDoesNotEnterANonexistentThunk/2",
        "(import (for (rnrs) run expand) (rnrs eval)) (define events '()) (guard (c ((assertion-violation? c) (reverse events))) (dynamic-wind (lambda () (set! events (cons 'before events))) (lambda () (set! events (cons 'body events))) #f))",
        "write",
        "(before body)",
    );
}
#[test]
fn java_0160_coresyntaxcontrolcontracttest_dynamicwindchecksdelayedcallsanddoesnotenteranonexistentthunk_3()
 {
    check(
        "CoreSyntaxControlContractTest#dynamicWindChecksDelayedCallsAndDoesNotEnterANonexistentThunk/3 [输入 1]",
        "(import (for (rnrs) run expand) (rnrs eval)) (call-with-values (lambda () (dynamic-wind (lambda () (values)) values (lambda () (values)))) list)",
        "write",
        "()",
    );
    check(
        "CoreSyntaxControlContractTest#dynamicWindChecksDelayedCallsAndDoesNotEnterANonexistentThunk/3 [输入 2]",
        "(import (for (rnrs) run expand) (rnrs eval)) (call-with-values (lambda () (dynamic-wind (lambda () (values 1 2 3)) values (lambda () (values 1 2 3)))) list)",
        "write",
        "()",
    );
}
#[test]
fn java_0161_coresyntaxcontrolcontracttest_siblingcontinuationtransfersleavethecommonwindextentinplace_1()
 {
    check(
        "CoreSyntaxControlContractTest#siblingContinuationTransfersLeaveTheCommonWindExtentInPlace/1",
        "(import (for (rnrs) run expand) (rnrs eval)) (let ((events '()) (saved #f) (phase 0)) (define (note x) (set! events (cons x events))) (dynamic-wind (lambda () (note 'outer-in)) (lambda () (dynamic-wind (lambda () (note 'a-in)) (lambda () (call/cc (lambda (k) (set! saved k))) (note 'a-body)) (lambda () (note 'a-out))) (dynamic-wind (lambda () (note 'b-in)) (lambda () (note 'b-body) (when (= phase 0) (set! phase 1) (saved 42))) (lambda () (note 'b-out)))) (lambda () (note 'outer-out))) (reverse events))",
        "write",
        "(outer-in a-in a-body a-out b-in b-body b-out a-in a-body a-out b-in b-body b-out outer-out)",
    );
}
#[test]
fn java_0162_coresyntaxcontrolcontracttest_beforecanabandonareentrywithoutactivatingthatwind_1() {
    check(
        "CoreSyntaxControlContractTest#beforeCanAbandonAReentryWithoutActivatingThatWind/1",
        "(import (for (rnrs) run expand) (rnrs eval)) (let ((events '()) (saved #f) (phase 0)) (define (note x) (set! events (cons x events))) (call/cc (lambda (escape) (dynamic-wind (lambda () (note 'before) (when (= phase 1) (escape 'blocked))) (lambda () (call/cc (lambda (k) (set! saved k))) (note 'body)) (lambda () (note 'after))) (set! phase 1) (saved 42))) (reverse events))",
        "write",
        "(before body after before)",
    );
}
#[test]
fn java_0163_coresyntaxcontrolcontracttest_beforecanabandonareentrywithoutactivatingthatwind_2() {
    check(
        "CoreSyntaxControlContractTest#beforeCanAbandonAReentryWithoutActivatingThatWind/2",
        "(import (for (rnrs) run expand) (rnrs eval)) (let ((n 0)) (call/cc (lambda (k) (dynamic-wind values (lambda () (dynamic-wind values (lambda () (set! n (+ n 1)) (k)) (lambda () (set! n (+ n 2)) (k)))) (lambda () (set! n (+ n 4)))))) n)",
        "write",
        "7",
    );
}
#[test]
fn java_0164_coresyntaxcontrolcontracttest_controlprocedurescheckpublicarityandactualcallbackrestrictions_5()
 {
    check(
        "CoreSyntaxControlContractTest#controlProceduresCheckPublicArityAndActualCallbackRestrictions/5",
        "(import (for (rnrs) run expand) (rnrs eval)) (call/cc (lambda (escape) (call-with-values (lambda () (escape 42)) (lambda (x y) 0))))",
        "write",
        "42",
    );
}
#[test]
fn java_0165_coresyntaxcontrolcontracttest_assertionsevaluateonceandretainthefailedexpressionasanirritant_2()
 {
    check(
        "CoreSyntaxControlContractTest#assertionsEvaluateOnceAndRetainTheFailedExpressionAsAnIrritant/2",
        "(import (for (rnrs) run expand) (rnrs eval)) (guard (c ((assertion-violation? c) (list (message-condition? c) (condition-irritants c)))) (assert (= 1 2)))",
        "write",
        "(#t ((= 1 2)))",
    );
}
#[test]
fn java_0166_customporttest_allsixconstructorscheckargumentswithoutcallingcallbacks_1() {
    check(
        "CustomPortTest#allSixConstructorsCheckArgumentsWithoutCallingCallbacks/1",
        "(import (rnrs) (rnrs eval)) (define (fail . args) (raise 'unexpected)) (map (lambda (p) (list (input-port? p) (output-port? p) (binary-port? p))) (list (make-custom-binary-input-port \"i\" fail #f #f #f) (make-custom-binary-output-port \"o\" fail #f #f #f) (make-custom-binary-input/output-port \"io\" fail fail #f #f #f) (make-custom-textual-input-port \"i\" fail #f #f #f) (make-custom-textual-output-port \"o\" fail #f #f #f) (make-custom-textual-input/output-port \"io\" fail fail #f #f #f)))",
        "write",
        "((#t #f #t) (#f #t #t) (#t #t #t) (#t #f #f) (#f #t #f) (#t #t #f))",
    );
}
#[test]
fn java_0167_customporttest_allsixconstructorscheckargumentswithoutcallingcallbacks_2() {
    check(
        "CustomPortTest#allSixConstructorsCheckArgumentsWithoutCallingCallbacks/2 [输入 1]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (make-custom-binary-input-port 1 (lambda args 0) #f #f #f))",
        "write",
        "#t",
    );
    check(
        "CustomPortTest#allSixConstructorsCheckArgumentsWithoutCallingCallbacks/2 [输入 2]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (make-custom-binary-input-port \"x\" #f #f #f #f))",
        "write",
        "#t",
    );
    check(
        "CustomPortTest#allSixConstructorsCheckArgumentsWithoutCallingCallbacks/2 [输入 3]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (make-custom-binary-input-port \"x\" (lambda args 0) 1 #f #f))",
        "write",
        "#t",
    );
}
#[test]
fn java_0168_customporttest_textualreadlookaheadandslicesuseunicodescalars_1() {
    check(
        "CustomPortTest#textualReadLookaheadAndSlicesUseUnicodeScalars/1",
        "(import (rnrs) (rnrs eval)) (define source (open-string-input-port \"\\x1f600;AB\")) (define p (make-custom-textual-input-port \"fixture\" (lambda (buffer start count) (let ((n (get-string-n! source buffer start count))) (if (eof-object? n) 0 n))) (lambda () (port-position source)) (lambda (position) (set-port-position! source position)) #f)) (define target (make-string 4 #\\.)) (list (peek-char p) (get-char p) (get-string-n! p target 1 3) target (eof-object? (get-string-n p 2)) (port-eof? p))",
        "write",
        "(#\\x1f600 #\\x1f600 2 \".AB.\" #t #t)",
    );
}
#[test]
fn java_0169_customporttest_binarylookaheadpositionsandseekdonotlosebufferedbytes_1() {
    check(
        "CustomPortTest#binaryLookaheadPositionsAndSeekDoNotLoseBufferedBytes/1",
        "(import (rnrs) (rnrs eval)) (define source (open-bytevector-input-port #vu8(4 5 255))) (define p (make-custom-binary-input-port \"fixture\" (lambda (buffer start count) (let ((n (get-bytevector-n! source buffer start count))) (if (eof-object? n) 0 n))) (lambda () (port-position source)) (lambda (position) (set-port-position! source position)) #f)) (list (port-position p) (lookahead-u8 p) (port-position p) (get-u8 p) (port-position p) (get-bytevector-all p) (eof-object? (get-u8 p)) (begin (set-port-position! p 0) (get-u8 p)))",
        "write",
        "(0 4 0 4 1 #vu8(5 255) #t 4)",
    );
}
#[test]
fn java_0170_customporttest_textualpositioncookiespreservelookaheadandareopaque_1() {
    check(
        "CustomPortTest#textualPositionCookiesPreserveLookaheadAndAreOpaque/1",
        "(import (rnrs) (rnrs eval)) (define source (open-string-input-port \"\\x1f600;A\")) (define p (make-custom-textual-input-port \"fixture\" (lambda (buffer start count) (let ((n (get-string-n! source buffer start count))) (if (eof-object? n) 0 n))) (lambda () (port-position source)) (lambda (position) (set-port-position! source position)) #f)) (define pos (begin (peek-char p) (port-position p))) (define first (get-char p)) (set-port-position! p pos) (list first (get-char p) (get-char p) (eof-object? (get-char p)))",
        "write",
        "(#\\x1f600 #\\x1f600 #\\x41 #t)",
    );
}
#[test]
fn java_0171_customporttest_textualpositioncookiespreservelookaheadandareopaque_2() {
    check(
        "CustomPortTest#textualPositionCookiesPreserveLookaheadAndAreOpaque/2",
        "(import (rnrs) (rnrs eval)) (define received #f) (define p (make-custom-textual-input-port \"cookie\" (lambda args 0) (lambda () '(marker)) (lambda (pos) (set! received pos)) #f)) (set-port-position! p (port-position p)) received",
        "write",
        "(marker)",
    );
}
#[test]
fn java_0172_customporttest_getandsetpositioncapabilitiesareindependent_1() {
    check(
        "CustomPortTest#getAndSetPositionCapabilitiesAreIndependent/1",
        "(import (rnrs) (rnrs eval)) (define stored 0) (define r (make-custom-binary-input-port \"r\" (lambda args 0) (lambda () 7) #f #f)) (define w (make-custom-binary-output-port \"w\" (lambda args 1) #f (lambda (pos) (set! stored pos)) #f)) (set-port-position! w 1000000000000000000000000000000) (list (port-has-port-position? r) (port-has-set-port-position!? r) (port-has-port-position? w) (port-has-set-port-position!? w) (port-position r) stored)",
        "write",
        "(#t #f #f #t 7 1000000000000000000000000000000)",
    );
}
#[test]
fn java_0173_customporttest_callbacksvalidatecountsandpositiononlywhenrequested_1() {
    check(
        "CustomPortTest#callbacksValidateCountsAndPositionOnlyWhenRequested/1 [输入 1]",
        "(import (rnrs) (rnrs eval)) (define p (make-custom-binary-input-port \"bad\" (lambda args -1) #f #f #f)) (guard (c ((assertion-violation? c) #t)) (get-u8 p))",
        "write",
        "#t",
    );
    check(
        "CustomPortTest#callbacksValidateCountsAndPositionOnlyWhenRequested/1 [输入 2]",
        "(import (rnrs) (rnrs eval)) (define p (make-custom-binary-input-port \"bad\" (lambda args 2) #f #f #f)) (guard (c ((assertion-violation? c) #t)) (get-u8 p))",
        "write",
        "#t",
    );
    check(
        "CustomPortTest#callbacksValidateCountsAndPositionOnlyWhenRequested/1 [输入 3]",
        "(import (rnrs) (rnrs eval)) (define p (make-custom-binary-input-port \"bad\" (lambda args 1.0) #f #f #f)) (guard (c ((assertion-violation? c) #t)) (get-u8 p))",
        "write",
        "#t",
    );
    check(
        "CustomPortTest#callbacksValidateCountsAndPositionOnlyWhenRequested/1 [输入 4]",
        "(import (rnrs) (rnrs eval)) (define p (make-custom-binary-input-port \"bad\" (lambda args #f) #f #f #f)) (guard (c ((assertion-violation? c) #t)) (get-u8 p))",
        "write",
        "#t",
    );
    check(
        "CustomPortTest#callbacksValidateCountsAndPositionOnlyWhenRequested/1 [输入 5]",
        "(import (rnrs) (rnrs eval)) (define p (make-custom-binary-input-port \"bad\" (lambda args (values)) #f #f #f)) (guard (c ((assertion-violation? c) #t)) (get-u8 p))",
        "write",
        "#t",
    );
    check(
        "CustomPortTest#callbacksValidateCountsAndPositionOnlyWhenRequested/1 [输入 6]",
        "(import (rnrs) (rnrs eval)) (define p (make-custom-binary-input-port \"bad\" (lambda args (values 0 1)) #f #f #f)) (guard (c ((assertion-violation? c) #t)) (get-u8 p))",
        "write",
        "#t",
    );
}
#[test]
fn java_0174_customporttest_callbacksvalidatecountsandpositiononlywhenrequested_2() {
    check(
        "CustomPortTest#callbacksValidateCountsAndPositionOnlyWhenRequested/2 [输入 1]",
        "(import (rnrs) (rnrs eval)) (define p (make-custom-textual-output-port \"bad\" (lambda args -1) #f #f #f)) (guard (c ((assertion-violation? c) #t)) (put-char p #\\a))",
        "write",
        "#t",
    );
    check(
        "CustomPortTest#callbacksValidateCountsAndPositionOnlyWhenRequested/2 [输入 2]",
        "(import (rnrs) (rnrs eval)) (define p (make-custom-textual-output-port \"bad\" (lambda args 2) #f #f #f)) (guard (c ((assertion-violation? c) #t)) (put-char p #\\a))",
        "write",
        "#t",
    );
    check(
        "CustomPortTest#callbacksValidateCountsAndPositionOnlyWhenRequested/2 [输入 3]",
        "(import (rnrs) (rnrs eval)) (define p (make-custom-textual-output-port \"bad\" (lambda args 1.0) #f #f #f)) (guard (c ((assertion-violation? c) #t)) (put-char p #\\a))",
        "write",
        "#t",
    );
    check(
        "CustomPortTest#callbacksValidateCountsAndPositionOnlyWhenRequested/2 [输入 4]",
        "(import (rnrs) (rnrs eval)) (define p (make-custom-textual-output-port \"bad\" (lambda args #f) #f #f #f)) (guard (c ((assertion-violation? c) #t)) (put-char p #\\a))",
        "write",
        "#t",
    );
    check(
        "CustomPortTest#callbacksValidateCountsAndPositionOnlyWhenRequested/2 [输入 5]",
        "(import (rnrs) (rnrs eval)) (define p (make-custom-textual-output-port \"bad\" (lambda args (values)) #f #f #f)) (guard (c ((assertion-violation? c) #t)) (put-char p #\\a))",
        "write",
        "#t",
    );
    check(
        "CustomPortTest#callbacksValidateCountsAndPositionOnlyWhenRequested/2 [输入 6]",
        "(import (rnrs) (rnrs eval)) (define p (make-custom-textual-output-port \"bad\" (lambda args (values 0 1)) #f #f #f)) (guard (c ((assertion-violation? c) #t)) (put-char p #\\a))",
        "write",
        "#t",
    );
}
#[test]
fn java_0175_customporttest_callbacksvalidatecountsandpositiononlywhenrequested_3() {
    check(
        "CustomPortTest#callbacksValidateCountsAndPositionOnlyWhenRequested/3 [输入 1]",
        "(import (rnrs) (rnrs eval)) (define p (make-custom-binary-input-port \"bad\" (lambda args 0) (lambda () -1) #f #f)) (guard (c ((assertion-violation? c) #t)) (port-position p))",
        "write",
        "#t",
    );
    check(
        "CustomPortTest#callbacksValidateCountsAndPositionOnlyWhenRequested/3 [输入 2]",
        "(import (rnrs) (rnrs eval)) (define p (make-custom-binary-input-port \"bad\" (lambda args 0) (lambda () 1.0) #f #f)) (guard (c ((assertion-violation? c) #t)) (port-position p))",
        "write",
        "#t",
    );
    check(
        "CustomPortTest#callbacksValidateCountsAndPositionOnlyWhenRequested/3 [输入 3]",
        "(import (rnrs) (rnrs eval)) (define p (make-custom-binary-input-port \"bad\" (lambda args 0) (lambda () 'cookie) #f #f)) (guard (c ((assertion-violation? c) #t)) (port-position p))",
        "write",
        "#t",
    );
    check(
        "CustomPortTest#callbacksValidateCountsAndPositionOnlyWhenRequested/3 [输入 4]",
        "(import (rnrs) (rnrs eval)) (define p (make-custom-binary-input-port \"bad\" (lambda args 0) (lambda () (values)) #f #f)) (guard (c ((assertion-violation? c) #t)) (port-position p))",
        "write",
        "#t",
    );
    check(
        "CustomPortTest#callbacksValidateCountsAndPositionOnlyWhenRequested/3 [输入 5]",
        "(import (rnrs) (rnrs eval)) (define p (make-custom-binary-input-port \"bad\" (lambda args 0) (lambda () (values 0 1)) #f #f)) (guard (c ((assertion-violation? c) #t)) (port-position p))",
        "write",
        "#t",
    );
}
#[test]
fn java_0176_customporttest_zerocountoperationsdonotcallthereadorwritehandlers_1() {
    check(
        "CustomPortTest#zeroCountOperationsDoNotCallTheReadOrWriteHandlers/1",
        "(import (rnrs) (rnrs eval)) (define (fail . args) (raise 'unexpected)) (define p (make-custom-textual-input/output-port \"t\" fail fail #f #f #f)) (define q (make-custom-binary-input/output-port \"b\" fail fail #f #f #f)) (put-string p \"\") (put-bytevector q #vu8()) (list (get-string-n p 0) (get-string-n! p (make-string 0) 0 0) (get-bytevector-n q 0) (get-bytevector-n! q (make-bytevector 0) 0 0))",
        "write",
        "(\"\" 0 #vu8() 0)",
    );
}
#[test]
fn java_0177_customporttest_customoutputhandleszeroprogressandretainsthesliceorder_1() {
    check(
        "CustomPortTest#customOutputHandlesZeroProgressAndRetainsTheSliceOrder/1",
        "(import (rnrs) (rnrs eval)) (define count 0) (define text \"\") (define p (make-custom-textual-output-port \"out\" (lambda (buffer start n) (set! count (+ count 1)) (if (= count 1) 0 (begin (set! text (string-append text (substring buffer start (+ start 1)))) 1))) #f #f #f)) (put-string p \".A\\x1f600;.\" 1 2) (newline p) (flush-output-port p) (list text count)",
        "write",
        "(\"A😀\\n\" 4)",
    );
}
#[test]
fn java_0178_customporttest_closerunsonceevenwhenthehandlerfailsandacceptsmultiplevalues_1() {
    check(
        "CustomPortTest#closeRunsOnceEvenWhenTheHandlerFailsAndAcceptsMultipleValues/1",
        "(import (rnrs) (rnrs eval)) (define n 0) (define p (make-custom-binary-output-port \"out\" (lambda args 1) #f #f (lambda () (set! n (+ n 1)) (values 1 2)))) (close-port p) (close-output-port p) (list n (guard (c ((assertion-violation? c) #t)) (put-u8 p 1)))",
        "write",
        "(1 #t)",
    );
}
#[test]
fn java_0179_customporttest_closerunsonceevenwhenthehandlerfailsandacceptsmultiplevalues_2() {
    check(
        "CustomPortTest#closeRunsOnceEvenWhenTheHandlerFailsAndAcceptsMultipleValues/2",
        "(import (rnrs) (rnrs eval)) (define n 0) (define p (make-custom-binary-input-port \"in\" (lambda args 0) #f #f (lambda () (set! n (+ n 1)) (raise 'failure)))) (define caught (guard (c (else c)) (close-port p))) (close-port p) (list caught n)",
        "write",
        "(failure 1)",
    );
}
#[test]
fn java_0180_customporttest_schemeexceptionsandcontinuablehandlerskeepthecurrentdynamiccontext_1() {
    check(
        "CustomPortTest#schemeExceptionsAndContinuableHandlersKeepTheCurrentDynamicContext/1",
        "(import (rnrs) (rnrs eval)) (define p (make-custom-binary-input-port \"in\" (lambda args (raise 'read-failure)) #f #f #f)) (guard (c (else c)) (get-u8 p))",
        "write",
        "read-failure",
    );
}
#[test]
fn java_0181_customporttest_schemeexceptionsandcontinuablehandlerskeepthecurrentdynamiccontext_2() {
    check(
        "CustomPortTest#schemeExceptionsAndContinuableHandlersKeepTheCurrentDynamicContext/2",
        "(import (rnrs) (rnrs eval)) (define events '()) (define (add x) (set! events (append events (list x)))) (define p (make-custom-binary-input-port \"in\" (lambda (b s n) (bytevector-u8-set! b s 9) (raise-continuable 'resume)) #f #f #f)) (let ((n (dynamic-wind (lambda () (add 'before)) (lambda () (with-exception-handler (lambda (c) (add 'condition) 1) (lambda () (get-u8 p)))) (lambda () (add 'after))))) (list n events))",
        "write",
        "(9 (before condition after))",
    );
}
#[test]
fn java_0182_customporttest_oldcallbackcontinuationscannotcommittwice_1() {
    check(
        "CustomPortTest#oldCallbackContinuationsCannotCommitTwice/1",
        "(import (rnrs) (rnrs eval)) (define saved #f) (define phase 0) (define calls 0) (define p (make-custom-binary-input-port \"in\" (lambda (b s n) (set! calls (+ calls 1)) (bytevector-u8-set! b s 7) (call/cc (lambda (k) (set! saved k) 1))) #f #f #f)) (let ((answer (guard (c ((assertion-violation? c) #t)) (get-u8 p)))) (if (= phase 0) (begin (set! phase 1) (saved 1)) (list answer calls)))",
        "write",
        "(#t 1)",
    );
}
#[test]
fn java_0183_customporttest_closingaportinsideitsreadhandlerrejectsthependingresult_1() {
    check(
        "CustomPortTest#closingAPortInsideItsReadHandlerRejectsThePendingResult/1",
        "(import (rnrs) (rnrs eval)) (define p (make-custom-binary-input-port \"in\" (lambda (b s n) (close-port p) (bytevector-u8-set! b s 1) 1) #f #f #f)) (guard (c ((assertion-violation? c) #t)) (get-u8 p))",
        "write",
        "#t",
    );
}
#[test]
fn java_0184_customporttest_datumreaderandcharacterreadssharethesamecustombuffer_1() {
    check(
        "CustomPortTest#datumReaderAndCharacterReadsShareTheSameCustomBuffer/1",
        "(import (rnrs) (rnrs eval)) (define source (open-string-input-port \"#;ignored (1 \\\"\\x1f600;\\\") #(2 3)\")) (define p (make-custom-textual-input-port \"fixture\" (lambda (buffer start count) (let ((n (get-string-n! source buffer start count))) (if (eof-object? n) 0 n))) (lambda () (port-position source)) (lambda (position) (set-port-position! source position)) #f)) (list (get-datum p) (get-char p) (read p) (eof-object? (read p)))",
        "write",
        "((1 \"😀\") #\\x20 #(2 3) #t)",
    );
}
#[test]
fn java_0185_customporttest_datumreaderandcharacterreadssharethesamecustombuffer_2() {
    check(
        "CustomPortTest#datumReaderAndCharacterReadsShareTheSameCustomBuffer/2",
        "(import (rnrs) (rnrs eval)) (define source (open-string-input-port \"(\")) (define p (make-custom-textual-input-port \"fixture\" (lambda (buffer start count) (let ((n (get-string-n! source buffer start count))) (if (eof-object? n) 0 n))) (lambda () (port-position source)) (lambda (position) (set-port-position! source position)) #f)) (guard (c ((lexical-violation? c) (list (i/o-read-error? c) (eq? (i/o-error-port c) p)))) (get-datum p))",
        "write",
        "(#t #t)",
    );
}
#[test]
fn java_0186_customporttest_transcodingcustombinaryinputpreservesbomsurrogatesandcrlookahead_1() {
    check(
        "CustomPortTest#transcodingCustomBinaryInputPreservesBomSurrogatesAndCrLookahead/1",
        "(import (rnrs) (rnrs eval)) (define source (open-bytevector-input-port #vu8(255 254 65 0 61 216 0 222 13 0 10 0 66 0 13 0 67 0))) (define p (make-custom-binary-input-port \"fixture\" (lambda (buffer start count) (let ((n (get-bytevector-n! source buffer start count))) (if (eof-object? n) 0 n))) (lambda () (port-position source)) (lambda (position) (set-port-position! source position)) #f)) (define text (transcoded-port p (make-transcoder (utf-16-codec)))) (get-string-all text)",
        "write",
        "\"A😀\\nB\\nC\"",
    );
}
#[test]
fn java_0187_customporttest_transcodingcustombinaryinputpreservesbomsurrogatesandcrlookahead_2() {
    check(
        "CustomPortTest#transcodingCustomBinaryInputPreservesBomSurrogatesAndCrLookahead/2",
        "(import (rnrs) (rnrs eval)) (define source (open-bytevector-input-port #vu8(239 187 191 240 159 152 128 13 10))) (define p (make-custom-binary-input-port \"fixture\" (lambda (buffer start count) (let ((n (get-bytevector-n! source buffer start count))) (if (eof-object? n) 0 n))) (lambda () (port-position source)) (lambda (position) (set-port-position! source position)) #f)) (define text (transcoded-port p (native-transcoder))) (list (guard (c ((assertion-violation? c) #t)) (get-u8 p)) (get-char text) (get-char text) (port-eof? text))",
        "write",
        "(#t #\\x1f600 #\\xa #t)",
    );
}
#[test]
fn java_0188_customporttest_transcodingcustomoutputflushesandclosesthetransferredowner_1() {
    check(
        "CustomPortTest#transcodingCustomOutputFlushesAndClosesTheTransferredOwner/1",
        "(import (rnrs) (rnrs eval)) (let-values (((sink extract) (open-bytevector-output-port))) (let ((closed 0)) (let* ((raw (make-custom-binary-output-port \"out\" (lambda (b s n) (put-bytevector sink b s n) n) #f #f (lambda () (set! closed (+ closed 1))))) (text (transcoded-port raw (make-transcoder (utf-16-codec) (eol-style crlf))))) (display \"A\\x1f600;\" text) (newline text) (flush-output-port text) (close-port text) (close-port text) (list (extract) closed))))",
        "write",
        "(#vu8(254 255 0 65 216 61 222 0 0 13 0 10) 1)",
    );
}
#[test]
fn java_0189_customporttest_escapedreadcallbackscanreenteroncewithoutlosingthedynamicwind_1() {
    check(
        "CustomPortTest#escapedReadCallbacksCanReenterOnceWithoutLosingTheDynamicWind/1",
        "(import (rnrs) (rnrs eval)) (define saved #f) (define phase 0) (define leave #f) (define events '()) (define (add x) (set! events (append events (list x)))) (define p (make-custom-binary-input-port \"in\" (lambda (b s n) (bytevector-u8-set! b s 7) (call/cc (lambda (k) (set! saved k) (leave 'escaped)))) #f #f #f)) (let ((answer (call/cc (lambda (k) (set! leave k) (dynamic-wind (lambda () (add 'before)) (lambda () (get-u8 p)) (lambda () (add 'after))))))) (if (= phase 0) (begin (set! phase 1) (saved 1)) (list answer events)))",
        "write",
        "(7 (before after before after))",
    );
}
#[test]
fn java_0190_customporttest_reentrantreadscannotcommitanouterresultaftertheinnerread_1() {
    check(
        "CustomPortTest#reentrantReadsCannotCommitAnOuterResultAfterTheInnerRead/1",
        "(import (rnrs) (rnrs eval)) (define nested #f) (define p (make-custom-binary-input-port \"in\" (lambda (b s n) (unless nested (set! nested #t) (get-u8 p)) (bytevector-u8-set! b s 7) 1) #f #f #f)) (guard (c ((assertion-violation? c) #t)) (get-u8 p))",
        "write",
        "#t",
    );
}
#[test]
fn java_0191_customporttest_dualdirectionportscomposewithdatumwriterandlinereader_1() {
    check(
        "CustomPortTest#dualDirectionPortsComposeWithDatumWriterAndLineReader/1",
        "(import (rnrs) (rnrs eval)) (let-values (((sink extract) (open-string-output-port))) (let* ((source (open-string-input-port \"input\\n\")) (p (make-custom-textual-input/output-port \"duplex\" (lambda (b s n) (let ((read (get-string-n! source b s n))) (if (eof-object? read) 0 read))) (lambda (b s n) (put-string sink b s n) n) #f #f #f))) (put-datum p '(a 1)) (newline p) (list (get-line p) (extract))))",
        "write",
        "(\"input\" \"(a 1)\\n\")",
    );
}
#[test]
fn java_0192_customporttest_longcallbackstreamsuseboundedvmframesandnativeloopscheckthebudget_1() {
    check(
        "CustomPortTest#longCallbackStreamsUseBoundedVmFramesAndNativeLoopsCheckTheBudget/1",
        "(import (rnrs) (rnrs eval)) (define source (open-string-input-port (make-string 5000 #\\a))) (define p (make-custom-textual-input-port \"fixture\" (lambda (buffer start count) (let ((n (get-string-n! source buffer start count))) (if (eof-object? n) 0 n))) (lambda () (port-position source)) (lambda (position) (set-port-position! source position)) #f)) (string-length (get-string-all p))",
        "write",
        "5000",
    );
}
#[test]
fn java_0193_customporttest_customdatumstatemachinereadslongtokenswithoutreplayingtheprefix_1() {
    check(
        "CustomPortTest#customDatumStateMachineReadsLongTokensWithoutReplayingThePrefix/1",
        "(import (rnrs) (rnrs eval)) (define source (open-string-input-port (make-string 5000 #\\a))) (define p (make-custom-textual-input-port \"fixture\" (lambda (buffer start count) (let ((n (get-string-n! source buffer start count))) (if (eof-object? n) 0 n))) (lambda () (port-position source)) (lambda (position) (set-port-position! source position)) #f)) (string-length (symbol->string (read p)))",
        "write",
        "5000",
    );
}
#[test]
fn java_0194_customporttest_customtranscodererrormodeskeepthetextportidentityandrecoveratthenextbyte_1()
 {
    check(
        "CustomPortTest#customTranscoderErrorModesKeepTheTextPortIdentityAndRecoverAtTheNextByte/1",
        "(import (rnrs) (rnrs eval)) (define source (open-bytevector-input-port #vu8(13 255 66))) (define p (make-custom-binary-input-port \"fixture\" (lambda (buffer start count) (let ((n (get-bytevector-n! source buffer start count))) (if (eof-object? n) 0 n))) (lambda () (port-position source)) (lambda (position) (set-port-position! source position)) #f)) (define text (transcoded-port p (make-transcoder (utf-8-codec) (eol-style lf) (error-handling-mode raise)))) (list (get-char text) (guard (c ((i/o-decoding-error? c) (eq? text (i/o-error-port c)))) (get-char text)) (get-char text))",
        "write",
        "(#\\xa #t #\\x42)",
    );
}
#[test]
fn java_0195_derivedsyntaxtest_definitionswithoutinitializerscreateanassignablelocation_1() {
    check(
        "DerivedSyntaxTest#definitionsWithoutInitializersCreateAnAssignableLocation/1",
        "(import (rnrs)) (define x) (set! x 3) x",
        "write",
        "3",
    );
}
#[test]
fn java_0196_derivedsyntaxtest_definitionswithoutinitializerscreateanassignablelocation_2() {
    check(
        "DerivedSyntaxTest#definitionsWithoutInitializersCreateAnAssignableLocation/2",
        "((lambda () (define x) (set! x 4) x))",
        "write",
        "4",
    );
}
#[test]
fn java_0197_derivedsyntaxtest_logicalformsshortcircuitpreservevaluesandtailcalls_1() {
    check(
        "DerivedSyntaxTest#logicalFormsShortCircuitPreserveValuesAndTailCalls/1",
        "(list (and) (or) (and 1 3) (or #f '()) (or 9 unbound))",
        "write",
        "(#t #f 3 () 9)",
    );
}
#[test]
fn java_0198_derivedsyntaxtest_logicalformsshortcircuitpreservevaluesandtailcalls_2() {
    check(
        "DerivedSyntaxTest#logicalFormsShortCircuitPreserveValuesAndTailCalls/2",
        "(and #f unbound)",
        "write",
        "#f",
    );
}
#[test]
fn java_0199_derivedsyntaxtest_logicalformsshortcircuitpreservevaluesandtailcalls_6() {
    check(
        "DerivedSyntaxTest#logicalFormsShortCircuitPreserveValuesAndTailCalls/6",
        "(or (values) #t)",
        "error",
        "values",
    );
}
#[test]
fn java_0200_derivedsyntaxtest_condevaluatestestonceandsupportsreceiverandmultiplevalues_1() {
    check(
        "DerivedSyntaxTest#condEvaluatesTestOnceAndSupportsReceiverAndMultipleValues/1",
        "(define n 0) (list (cond ((begin (set! n (+ n 1)) 4)) (else 0)) n)",
        "write",
        "(4 1)",
    );
}
#[test]
fn java_0201_derivedsyntaxtest_condevaluatestestonceandsupportsreceiverandmultiplevalues_2() {
    check(
        "DerivedSyntaxTest#condEvaluatesTestOnceAndSupportsReceiverAndMultipleValues/2",
        "(cond ((memv 2 '(1 2 3)) => length) (else 0))",
        "write",
        "2",
    );
}
#[test]
fn java_0202_derivedsyntaxtest_condevaluatestestonceandsupportsreceiverandmultiplevalues_3() {
    check(
        "DerivedSyntaxTest#condEvaluatesTestOnceAndSupportsReceiverAndMultipleValues/3",
        "(cond (#f unbound) (else 2))",
        "write",
        "2",
    );
}
#[test]
fn java_0203_derivedsyntaxtest_condevaluatestestonceandsupportsreceiverandmultiplevalues_4() {
    check(
        "DerivedSyntaxTest#condEvaluatesTestOnceAndSupportsReceiverAndMultipleValues/4",
        "(cond (#t (values 1 2)))",
        "value_count",
        "2",
    );
}
#[test]
fn java_0204_derivedsyntaxtest_condevaluatestestonceandsupportsreceiverandmultiplevalues_5() {
    check(
        "DerivedSyntaxTest#condEvaluatesTestOnceAndSupportsReceiverAndMultipleValues/5",
        "(cond (else 1) (#t 2))",
        "error",
        "compile",
    );
}
#[test]
fn java_0205_derivedsyntaxtest_condevaluatestestonceandsupportsreceiverandmultiplevalues_6() {
    check(
        "DerivedSyntaxTest#condEvaluatesTestOnceAndSupportsReceiverAndMultipleValues/6",
        "(cond (#t => car 1))",
        "error",
        "compile",
    );
}
#[test]
fn java_0206_derivedsyntaxtest_namedletdoesnotexposeloopnametoinitializers_1() {
    check(
        "DerivedSyntaxTest#namedLetDoesNotExposeLoopNameToInitializers/1",
        "(let ((loop 10)) (let loop ((x loop)) x))",
        "write",
        "10",
    );
}
#[test]
fn java_0207_derivedsyntaxtest_namedletdoesnotexposeloopnametoinitializers_2() {
    check(
        "DerivedSyntaxTest#namedLetDoesNotExposeLoopNameToInitializers/2",
        "(let sum ((n 10000) (a 0)) (if (= n 0) a (sum (- n 1) (+ a n))))",
        "write",
        "50005000",
    );
}
#[test]
fn java_0208_derivedsyntaxtest_namedletdoesnotexposeloopnametoinitializers_3() {
    check(
        "DerivedSyntaxTest#namedLetDoesNotExposeLoopNameToInitializers/3",
        "(let loop ((x 1) (x 2)) x)",
        "error",
        "compile",
    );
}
#[test]
fn java_0209_derivedsyntaxtest_recursiveinitializationdistinguishesparallelandsequential_1() {
    check(
        "DerivedSyntaxTest#recursiveInitializationDistinguishesParallelAndSequential/1",
        "(letrec* ((x 1) (y (+ x 2))) y)",
        "write",
        "3",
    );
}
#[test]
fn java_0210_derivedsyntaxtest_recursiveinitializationdistinguishesparallelandsequential_2() {
    check(
        "DerivedSyntaxTest#recursiveInitializationDistinguishesParallelAndSequential/2",
        "(letrec ((x 1) (y x)) y)",
        "error",
        "uninitialized",
    );
}
#[test]
fn java_0211_derivedsyntaxtest_recursiveinitializationdistinguishesparallelandsequential_3() {
    check(
        "DerivedSyntaxTest#recursiveInitializationDistinguishesParallelAndSequential/3",
        "(letrec ((x (begin (set! x 1) 2))) x)",
        "error",
        "uninitialized",
    );
}
#[test]
fn java_0212_derivedsyntaxtest_recursiveinitializationdistinguishesparallelandsequential_4() {
    check(
        "DerivedSyntaxTest#recursiveInitializationDistinguishesParallelAndSequential/4",
        "(letrec ((a (lambda (n) (if (= n 0) #t (b (- n 1))))) (b (lambda (n) (if (= n 0) #f (a (- n 1)))))) (a 10000))",
        "write",
        "#t",
    );
}
#[test]
fn java_0213_derivedsyntaxtest_multiplevaluebindingsrespectscopeandrestarity_1() {
    check(
        "DerivedSyntaxTest#multipleValueBindingsRespectScopeAndRestArity/1",
        "(let ((a 9)) (let-values (((a) 1) ((b) a)) (list a b)))",
        "write",
        "(1 9)",
    );
}
#[test]
fn java_0214_derivedsyntaxtest_multiplevaluebindingsrespectscopeandrestarity_2() {
    check(
        "DerivedSyntaxTest#multipleValueBindingsRespectScopeAndRestArity/2",
        "(let ((a 9)) (let*-values (((a) 1) ((b) a)) (list a b)))",
        "write",
        "(1 1)",
    );
}
#[test]
fn java_0215_derivedsyntaxtest_multiplevaluebindingsrespectscopeandrestarity_3() {
    check(
        "DerivedSyntaxTest#multipleValueBindingsRespectScopeAndRestArity/3",
        "(let-values (((a . rest) (values 1 2 3))) (list a rest))",
        "write",
        "(1 (2 3))",
    );
}
#[test]
fn java_0216_derivedsyntaxtest_multiplevaluebindingsrespectscopeandrestarity_4() {
    check(
        "DerivedSyntaxTest#multipleValueBindingsRespectScopeAndRestArity/4",
        "(let-values ((all (values 1 2))) all)",
        "write",
        "(1 2)",
    );
}
#[test]
fn java_0217_derivedsyntaxtest_multiplevaluebindingsrespectscopeandrestarity_5() {
    check(
        "DerivedSyntaxTest#multipleValueBindingsRespectScopeAndRestArity/5",
        "(let-values ((() (values))) 4)",
        "write",
        "4",
    );
}
#[test]
fn java_0218_derivedsyntaxtest_multiplevaluebindingsrespectscopeandrestarity_6() {
    check(
        "DerivedSyntaxTest#multipleValueBindingsRespectScopeAndRestArity/6",
        "(let*-values (((x) 1) ((x) 2)) x)",
        "write",
        "2",
    );
}
#[test]
fn java_0219_derivedsyntaxtest_multiplevaluebindingsrespectscopeandrestarity_7() {
    check(
        "DerivedSyntaxTest#multipleValueBindingsRespectScopeAndRestArity/7",
        "(let-values (((a b) (values 1))) a)",
        "error",
        "arity",
    );
}
#[test]
fn java_0220_derivedsyntaxtest_multiplevaluebindingsrespectscopeandrestarity_8() {
    check(
        "DerivedSyntaxTest#multipleValueBindingsRespectScopeAndRestArity/8",
        "(let-values (((a) 1) ((a) 2)) a)",
        "error",
        "compile",
    );
}
#[test]
fn java_0221_derivedsyntaxtest_caseuseseqvandevaluateskeyonce_1() {
    check(
        "DerivedSyntaxTest#caseUsesEqvAndEvaluatesKeyOnce/1",
        "(define n 0) (list (case (begin (set! n (+ n 1)) 'b) ((a) 'bad) ((b c) 'ok) (else 'bad)) n)",
        "write",
        "(ok 1)",
    );
}
#[test]
fn java_0222_derivedsyntaxtest_caseuseseqvandevaluateskeyonce_2() {
    check(
        "DerivedSyntaxTest#caseUsesEqvAndEvaluatesKeyOnce/2",
        "(case 3 ((4) 9))",
        "write",
        "#<unspecified>",
    );
}
#[test]
fn java_0223_derivedsyntaxtest_caseuseseqvandevaluateskeyonce_3() {
    check(
        "DerivedSyntaxTest#caseUsesEqvAndEvaluatesKeyOnce/3",
        "(let ((memv #f)) (case 2 ((2) 1) (else 0)))",
        "write",
        "1",
    );
}
#[test]
fn java_0224_derivedsyntaxtest_whenunlessanddopreservesimultaneousupdates_1() {
    check(
        "DerivedSyntaxTest#whenUnlessAndDoPreserveSimultaneousUpdates/1",
        "(let ((x 0)) (when #t (set! x 2)) (list x (unless #f 1)))",
        "write",
        "(2 1)",
    );
}
#[test]
fn java_0225_derivedsyntaxtest_whenunlessanddopreservesimultaneousupdates_2() {
    check(
        "DerivedSyntaxTest#whenUnlessAndDoPreserveSimultaneousUpdates/2",
        "(do ((a 0 b) (b 1 (+ a b)) (n 0 (+ n 1))) ((= n 4) (list b a)))",
        "write",
        "(5 3)",
    );
}
#[test]
fn java_0226_derivedsyntaxtest_whenunlessanddopreservesimultaneousupdates_3() {
    check(
        "DerivedSyntaxTest#whenUnlessAndDoPreserveSimultaneousUpdates/3",
        "(do ((n 10000 (- n 1)) (a 0 (+ a n))) ((= n 0) a))",
        "write",
        "50005000",
    );
}
#[test]
fn java_0227_derivedsyntaxtest_quasiquotehandlesnestedmarkersdottedtailssplicesandvectors_1() {
    check(
        "DerivedSyntaxTest#quasiquoteHandlesNestedMarkersDottedTailsSplicesAndVectors/1",
        "`(a ,(+ 1 2) ,@(list 4 5) . ,6)",
        "write",
        "(a 3 4 5 . 6)",
    );
}
#[test]
fn java_0228_derivedsyntaxtest_quasiquotehandlesnestedmarkersdottedtailssplicesandvectors_2() {
    check(
        "DerivedSyntaxTest#quasiquoteHandlesNestedMarkersDottedTailsSplicesAndVectors/2",
        "`#(1 ,@(list 2 3))",
        "write",
        "#(1 2 3)",
    );
}
#[test]
fn java_0229_derivedsyntaxtest_quasiquotehandlesnestedmarkersdottedtailssplicesandvectors_3() {
    check(
        "DerivedSyntaxTest#quasiquoteHandlesNestedMarkersDottedTailsSplicesAndVectors/3",
        "`(a `(b ,(+ 1 2)))",
        "write",
        "(a (quasiquote (b (unquote (+ 1 2)))))",
    );
}
#[test]
fn java_0230_derivedsyntaxtest_quasiquotehandlesnestedmarkersdottedtailssplicesandvectors_4() {
    check(
        "DerivedSyntaxTest#quasiquoteHandlesNestedMarkersDottedTailsSplicesAndVectors/4",
        "(let ((cons #f) (append #f) (list #f)) `(1 ,2))",
        "write",
        "(1 2)",
    );
}
#[test]
fn java_0231_derivedsyntaxtest_quasiquotehandlesnestedmarkersdottedtailssplicesandvectors_5() {
    check(
        "DerivedSyntaxTest#quasiquoteHandlesNestedMarkersDottedTailsSplicesAndVectors/5",
        "`,@(list 1 2)",
        "error",
        "compile",
    );
}
#[test]
fn java_0232_derivedsyntaxtest_quasiquotehandlesnestedmarkersdottedtailssplicesandvectors_6() {
    check(
        "DerivedSyntaxTest#quasiquoteHandlesNestedMarkersDottedTailsSplicesAndVectors/6",
        ",(list 1)",
        "error",
        "compile",
    );
}
#[test]
fn java_0233_derivedsyntaxtest_lexicalkeywordscanbeusedasprocedurenames_1() {
    check(
        "DerivedSyntaxTest#lexicalKeywordsCanBeUsedAsProcedureNames/1",
        "(let ((if +)) (if 1 2))",
        "write",
        "3",
    );
}
#[test]
fn java_0234_derivedsyntaxtest_lexicalkeywordscanbeusedasprocedurenames_2() {
    check(
        "DerivedSyntaxTest#lexicalKeywordsCanBeUsedAsProcedureNames/2",
        "(let ((lambda +)) (let ((x 1)) (lambda x 2)))",
        "write",
        "3",
    );
}
#[test]
fn java_0235_derivedsyntaxtest_lexicalkeywordscanbeusedasprocedurenames_3() {
    check(
        "DerivedSyntaxTest#lexicalKeywordsCanBeUsedAsProcedureNames/3",
        "(let ((let +)) (let 1 2))",
        "write",
        "3",
    );
}
#[test]
fn java_0236_derivedsyntaxtest_lexicalkeywordscanbeusedasprocedurenames_4() {
    check(
        "DerivedSyntaxTest#lexicalKeywordsCanBeUsedAsProcedureNames/4",
        "(let ((a 1) . bad) a)",
        "error",
        "compile",
    );
}
#[test]
fn java_0237_derivedsyntaxtest_lexicalkeywordscanbeusedasprocedurenames_5() {
    check(
        "DerivedSyntaxTest#lexicalKeywordsCanBeUsedAsProcedureNames/5",
        "((lambda (begin) (begin 1 2)) +)",
        "write",
        "3",
    );
}
#[test]
fn java_0238_derivedsyntaxtest_lexicalkeywordscanbeusedasprocedurenames_6() {
    check(
        "DerivedSyntaxTest#lexicalKeywordsCanBeUsedAsProcedureNames/6",
        "(+ 1 (define x 2))",
        "error",
        "compile",
    );
}
#[test]
fn java_0239_derivedsyntaxtest_lexicalkeywordscanbeusedasprocedurenames_7() {
    check(
        "DerivedSyntaxTest#lexicalKeywordsCanBeUsedAsProcedureNames/7",
        "(if #t (define x 2) 0)",
        "error",
        "compile",
    );
}
#[test]
fn java_0240_derivedsyntaxtest_caselambdaselectsthefirstmatchingclauseandcaptureslexicalcells_1() {
    check(
        "DerivedSyntaxTest#caseLambdaSelectsTheFirstMatchingClauseAndCapturesLexicalCells/1",
        "(define f (case-lambda (() 'zero) ((x) x) (all all))) (list (f) (f 4) (f 1 2 3))",
        "write",
        "(zero 4 (1 2 3))",
    );
}
#[test]
fn java_0241_derivedsyntaxtest_caselambdaselectsthefirstmatchingclauseandcaptureslexicalcells_2() {
    check(
        "DerivedSyntaxTest#caseLambdaSelectsTheFirstMatchingClauseAndCapturesLexicalCells/2",
        "((case-lambda (all 'first) ((a) 'second)) 1)",
        "write",
        "first",
    );
}
#[test]
fn java_0242_derivedsyntaxtest_caselambdaselectsthefirstmatchingclauseandcaptureslexicalcells_3() {
    check(
        "DerivedSyntaxTest#caseLambdaSelectsTheFirstMatchingClauseAndCapturesLexicalCells/3",
        "(let ((x 1)) (define f (case-lambda (() x) ((v) (set! x v)))) (f 3) (f))",
        "write",
        "3",
    );
}
#[test]
fn java_0243_derivedsyntaxtest_caselambdaselectsthefirstmatchingclauseandcaptureslexicalcells_4() {
    check(
        "DerivedSyntaxTest#caseLambdaSelectsTheFirstMatchingClauseAndCapturesLexicalCells/4",
        "((case-lambda))",
        "error",
        "arity",
    );
}
#[test]
fn java_0244_derivedsyntaxtest_caselambdaselectsthefirstmatchingclauseandcaptureslexicalcells_5() {
    check(
        "DerivedSyntaxTest#caseLambdaSelectsTheFirstMatchingClauseAndCapturesLexicalCells/5",
        "((case-lambda ((x) x)) 1 2)",
        "error",
        "arity",
    );
}
#[test]
fn java_0245_derivedsyntaxtest_caselambdaselectsthefirstmatchingclauseandcaptureslexicalcells_6() {
    check(
        "DerivedSyntaxTest#caseLambdaSelectsTheFirstMatchingClauseAndCapturesLexicalCells/6",
        "(letrec ((f (case-lambda (() 0) ((n) (if (= n 0) (f) (f (- n 1))))))) (f 10000))",
        "write",
        "0",
    );
}
#[test]
fn java_0246_derivedsyntaxtest_dottedpropersyntaxhasthesamemeaningaslistsyntax_1() {
    check(
        "DerivedSyntaxTest#dottedProperSyntaxHasTheSameMeaningAsListSyntax/1",
        "(+ . (1 2))",
        "write",
        "3",
    );
}
#[test]
fn java_0247_derivedsyntaxtest_dottedpropersyntaxhasthesamemeaningaslistsyntax_2() {
    check(
        "DerivedSyntaxTest#dottedProperSyntaxHasTheSameMeaningAsListSyntax/2",
        "((lambda (x . (y)) (+ x y)) 1 2)",
        "write",
        "3",
    );
}
#[test]
fn java_0248_derivedsyntaxtest_dottedpropersyntaxhasthesamemeaningaslistsyntax_3() {
    check(
        "DerivedSyntaxTest#dottedProperSyntaxHasTheSameMeaningAsListSyntax/3",
        "(let ((x 3)) `(a . ,x))",
        "write",
        "(a . 3)",
    );
}
#[test]
fn java_0249_derivedsyntaxtest_dottedpropersyntaxhasthesamemeaningaslistsyntax_4() {
    check(
        "DerivedSyntaxTest#dottedProperSyntaxHasTheSameMeaningAsListSyntax/4",
        "(lambda () (define x 1))",
        "error",
        "compile",
    );
}
#[test]
fn java_0250_derivedsyntaxtest_auxiliarycondkeywordsrespectlexicalbindings_1() {
    check(
        "DerivedSyntaxTest#auxiliaryCondKeywordsRespectLexicalBindings/1",
        "(let ((else #f)) (cond (else 1) (#t 4)))",
        "write",
        "4",
    );
}
#[test]
fn java_0251_derivedsyntaxtest_auxiliarycondkeywordsrespectlexicalbindings_2() {
    check(
        "DerivedSyntaxTest#auxiliaryCondKeywordsRespectLexicalBindings/2",
        "(let ((=> 3)) (cond (#t => 7)))",
        "write",
        "7",
    );
}
#[test]
fn java_0252_dynamiccontroltest_escapingrunsafterfrominnertoouter_1() {
    check(
        "DynamicControlTest#escapingRunsAfterFromInnerToOuter/1",
        "(define log '()) (define (push x) (set! log (cons x log))) (call/cc (lambda (escape) (dynamic-wind (lambda () #f) (lambda () (dynamic-wind (lambda () #f) (lambda () (escape 9)) (lambda () (push 'inner)))) (lambda () (push 'outer))))) (reverse log)",
        "write",
        "(inner outer)",
    );
}
#[test]
fn java_0253_dynamiccontroltest_multishotreentryrunsbeforeagain_1() {
    check(
        "DynamicControlTest#multiShotReentryRunsBeforeAgain/1",
        "(define log '()) (define saved #f) (define n 0) (define (push x) (set! log (cons x log))) (dynamic-wind (lambda () (push 'in)) (lambda () (call/cc (lambda (k) (set! saved k))) (push 'body)) (lambda () (push 'out))) (set! n (+ n 1)) (if (< n 3) (saved #f) (reverse log))",
        "write",
        "(in body out in body out in body out)",
    );
}
#[test]
fn java_0254_dynamiccontroltest_jumpwithinsamewinddoesnotrunhooksagain_1() {
    check(
        "DynamicControlTest#jumpWithinSameWindDoesNotRunHooksAgain/1",
        "(define log '()) (define (push x) (set! log (cons x log))) (dynamic-wind (lambda () (push 'in)) (lambda () (call/cc (lambda (k) (k 1))) (push 'done)) (lambda () (push 'out))) (reverse log)",
        "write",
        "(in done out)",
    );
}
#[test]
fn java_0255_dynamiccontroltest_aftercanabandonaninprogresstransfer_1() {
    check(
        "DynamicControlTest#afterCanAbandonAnInProgressTransfer/1",
        "(define log '()) (define answer (call/cc (lambda (escape) (dynamic-wind (lambda () #f) (lambda () (escape 'original)) (lambda () (set! log (cons 'after log)) (escape 'overridden)))))) (list answer log)",
        "write",
        "(overridden (after))",
    );
}
#[test]
fn java_0256_enginetest_bindingformsrespectinitializerscopeandorder_1() {
    check(
        "EngineTest#bindingFormsRespectInitializerScopeAndOrder/1",
        "(define x 10) (let ((x 2) (y x)) (+ x y))",
        "write",
        "12",
    );
}
#[test]
fn java_0257_enginetest_bindingformsrespectinitializerscopeandorder_2() {
    check(
        "EngineTest#bindingFormsRespectInitializerScopeAndOrder/2",
        "(let* ((x 2) (x (+ x 1))) (+ x 2))",
        "write",
        "5",
    );
}
#[test]
fn java_0258_enginetest_bindingformsrespectinitializerscopeandorder_3() {
    check(
        "EngineTest#bindingFormsRespectInitializerScopeAndOrder/3",
        "(letrec* ((f (lambda () x)) (x 3)) (f))",
        "write",
        "3",
    );
}
#[test]
fn java_0259_enginetest_bindingformsrespectinitializerscopeandorder_4() {
    check(
        "EngineTest#bindingFormsRespectInitializerScopeAndOrder/4",
        "(let () (begin (define x 8)) x)",
        "write",
        "8",
    );
}
#[test]
fn java_0260_enginetest_bindingformsrespectinitializerscopeandorder_5() {
    check(
        "EngineTest#bindingFormsRespectInitializerScopeAndOrder/5",
        "(letrec* ((x y) (y 3)) x)",
        "error",
        "uninitialized",
    );
}
#[test]
fn java_0261_enginetest_bindingformsrespectinitializerscopeandorder_6() {
    check(
        "EngineTest#bindingFormsRespectInitializerScopeAndOrder/6",
        "(letrec* ((x y) (y 3)) x)",
        "error_any",
        "",
    );
}
#[test]
fn java_0262_enginetest_bindingformsrespectinitializerscopeandorder_7() {
    check(
        "EngineTest#bindingFormsRespectInitializerScopeAndOrder/7",
        "(letrec* ((x (begin (set! y 2) 1)) (y 3)) x)",
        "error",
        "uninitialized",
    );
}
#[test]
fn java_0263_enginetest_bindingformsrespectinitializerscopeandorder_8() {
    check(
        "EngineTest#bindingFormsRespectInitializerScopeAndOrder/8",
        "(letrec* ((x (begin (set! y 2) 1)) (y 3)) x)",
        "error_any",
        "",
    );
}
#[test]
fn java_0264_enginetest_bindingformsrespectinitializerscopeandorder_9() {
    check(
        "EngineTest#bindingFormsRespectInitializerScopeAndOrder/9",
        "(let ((x 1) (x 2)) x)",
        "error",
        "compile",
    );
}
#[test]
fn java_0265_enginetest_bindingformsrespectinitializerscopeandorder_10() {
    check(
        "EngineTest#bindingFormsRespectInitializerScopeAndOrder/10",
        "(let ((x 1) (x 2)) x)",
        "error_any",
        "",
    );
}
#[test]
fn java_0266_enginetest_bindingformsrespectinitializerscopeandorder_11() {
    check(
        "EngineTest#bindingFormsRespectInitializerScopeAndOrder/11",
        "(letrec* ((sum (lambda (n a) (if (= n 0) a (sum (- n 1) (+ a n)))))) (sum 10000 0))",
        "write",
        "50005000",
    );
}
#[test]
fn java_0267_enginetest_internaldefinitionshavelexicalscopeandsharedslots_1() {
    check(
        "EngineTest#internalDefinitionsHaveLexicalScopeAndSharedSlots/1",
        "((lambda () (define (read) x) (define x 41) (define (inc) (set! x (+ x 1))) (inc) (read)))",
        "write",
        "42",
    );
}
#[test]
fn java_0268_enginetest_internaldefinitionshavelexicalscopeandsharedslots_2() {
    check(
        "EngineTest#internalDefinitionsHaveLexicalScopeAndSharedSlots/2",
        "((lambda () (define (even n) (if (= n 0) #t (odd (- n 1)))) (define (odd n) (if (= n 0) #f (even (- n 1)))) (even 10000)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0269_enginetest_internaldefinitionshavelexicalscopeandsharedslots_3() {
    check(
        "EngineTest#internalDefinitionsHaveLexicalScopeAndSharedSlots/3",
        "((lambda (x) ((lambda (y) ((lambda (z) (set! x (+ x y z)) x) 4)) 3)) 2)",
        "write",
        "9",
    );
}
#[test]
fn java_0270_enginetest_localslotsshadowglobalsevenbeforeinitialization_1() {
    check(
        "EngineTest#localSlotsShadowGlobalsEvenBeforeInitialization/1",
        "(define x 99) ((lambda () (define y x) (define x 1) y))",
        "error",
        "uninitialized",
    );
}
#[test]
fn java_0271_enginetest_localslotsshadowglobalsevenbeforeinitialization_2() {
    check(
        "EngineTest#localSlotsShadowGlobalsEvenBeforeInitialization/2",
        "(define x 99) ((lambda () (define y x) (define x 1) y))",
        "error_any",
        "",
    );
}
#[test]
fn java_0272_enginetest_localslotsshadowglobalsevenbeforeinitialization_3() {
    check(
        "EngineTest#localSlotsShadowGlobalsEvenBeforeInitialization/3",
        "((lambda () 1 (define x 2) x))",
        "error",
        "compile",
    );
}
#[test]
fn java_0273_enginetest_localslotsshadowglobalsevenbeforeinitialization_4() {
    check(
        "EngineTest#localSlotsShadowGlobalsEvenBeforeInitialization/4",
        "((lambda () 1 (define x 2) x))",
        "error_any",
        "",
    );
}
#[test]
fn java_0274_enginetest_localslotsshadowglobalsevenbeforeinitialization_5() {
    check(
        "EngineTest#localSlotsShadowGlobalsEvenBeforeInitialization/5",
        "((lambda (x) (define x 2) x) 1)",
        "write",
        "2",
    );
}
#[test]
fn java_0275_enginetest_localslotsshadowglobalsevenbeforeinitialization_6() {
    check(
        "EngineTest#localSlotsShadowGlobalsEvenBeforeInitialization/6",
        "(define x 99) (define f ((lambda (x) (lambda () x)) 1)) ((lambda (x) (f)) 2) x",
        "write",
        "99",
    );
}
#[test]
fn java_0276_enginetest_displayandexitarescopedtoevaluation_7() {
    check(
        "EngineTest#displayAndExitAreScopedToEvaluation/7",
        "(display)",
        "error",
        "arity",
    );
}
#[test]
fn java_0277_enginetest_displayandexitarescopedtoevaluation_8() {
    check(
        "EngineTest#displayAndExitAreScopedToEvaluation/8",
        "(display)",
        "error_any",
        "",
    );
}
#[test]
fn java_0278_enginetest_displayandexitarescopedtoevaluation_9() {
    check(
        "EngineTest#displayAndExitAreScopedToEvaluation/9",
        "(newline 1)",
        "error",
        "assertion",
    );
}
#[test]
fn java_0279_enginetest_displayandexitarescopedtoevaluation_10() {
    check(
        "EngineTest#displayAndExitAreScopedToEvaluation/10",
        "(newline 1)",
        "error_any",
        "",
    );
}
#[test]
fn java_0280_enginetest_displayandexitarescopedtoevaluation_11() {
    check(
        "EngineTest#displayAndExitAreScopedToEvaluation/11",
        "(newline 1 2)",
        "error",
        "arity",
    );
}
#[test]
fn java_0281_enginetest_displayandexitarescopedtoevaluation_12() {
    check(
        "EngineTest#displayAndExitAreScopedToEvaluation/12",
        "(newline 1 2)",
        "error_any",
        "",
    );
}
#[test]
fn java_0282_enginetest_displayandexitarescopedtoevaluation_13() {
    check(
        "EngineTest#displayAndExitAreScopedToEvaluation/13",
        "(exit 1 2)",
        "error",
        "arity",
    );
}
#[test]
fn java_0283_enginetest_displayandexitarescopedtoevaluation_14() {
    check(
        "EngineTest#displayAndExitAreScopedToEvaluation/14",
        "(exit 1 2)",
        "error_any",
        "",
    );
}
#[test]
fn java_0284_enginetest_exactintegersdonotwrapatlongboundary_1() {
    check(
        "EngineTest#exactIntegersDoNotWrapAtLongBoundary/1",
        "(+ 9223372036854775807 1)",
        "write",
        "9223372036854775808",
    );
}
#[test]
fn java_0285_enginetest_onlyfalseisfalseandbranchesarelazy_1() {
    check(
        "EngineTest#onlyFalseIsFalseAndBranchesAreLazy/1",
        "(if '() 1 unbound)",
        "write",
        "1",
    );
}
#[test]
fn java_0286_enginetest_onlyfalseisfalseandbranchesarelazy_2() {
    check(
        "EngineTest#onlyFalseIsFalseAndBranchesAreLazy/2",
        "(if #f unbound 2)",
        "write",
        "2",
    );
}
#[test]
fn java_0287_enginetest_lexicalclosurespreservemutablecells_1() {
    check(
        "EngineTest#lexicalClosuresPreserveMutableCells/1",
        "(define (counter n) (lambda () (set! n (+ n 1)) n)) (define next (counter 40)) (next) (next)",
        "write",
        "42",
    );
}
#[test]
fn java_0288_enginetest_closureusesdefinitionenvironmentratherthancallingenvironment_1() {
    check(
        "EngineTest#closureUsesDefinitionEnvironmentRatherThanCallingEnvironment/1",
        "(define x 1) (define (f) x) ((lambda (x) (f)) 99)",
        "write",
        "1",
    );
}
#[test]
fn java_0289_enginetest_argumentsevaluatelefttoright_1() {
    check(
        "EngineTest#argumentsEvaluateLeftToRight/1",
        "(define n 0) ((lambda (a b) n) (set! n (+ n 1)) (set! n (+ n 10)))",
        "write",
        "11",
    );
}
#[test]
fn java_0290_enginetest_nontailcallsreturntocaller_1() {
    check(
        "EngineTest#nonTailCallsReturnToCaller/1",
        "(define (f n) (if (= n 0) 1 (* n (f (- n 1))))) (f 6)",
        "write",
        "720",
    );
}
#[test]
fn java_0291_enginetest_deeptailcallsdonotgrowframes_1() {
    check(
        "EngineTest#deepTailCallsDoNotGrowFrames/1",
        "(define (sum n a) (if (= n 0) a (sum (- n 1) (+ a n)))) (sum 100000 0)",
        "write",
        "5000050000",
    );
}
#[test]
fn java_0292_enginetest_mutuallyrecursivetailcallsalsouseboundedframes_1() {
    check(
        "EngineTest#mutuallyRecursiveTailCallsAlsoUseBoundedFrames/1",
        "(define (even n) (if (= n 0) #t (odd (- n 1)))) (define (odd n) (if (= n 0) #f (even (- n 1)))) (even 100001)",
        "write",
        "#f",
    );
}
#[test]
fn java_0293_enginetest_infiniteloopexhaustsbudgetandenginecanbeusedagain_3() {
    check(
        "EngineTest#infiniteLoopExhaustsBudgetAndEngineCanBeUsedAgain/3",
        "(+ 1 2)",
        "write",
        "3",
    );
}
#[test]
fn java_0294_enginetest_failureshavecategoriesandsourcenames_1() {
    check(
        "EngineTest#failuresHaveCategoriesAndSourceNames/1",
        "(+ 1 #t)",
        "error_any",
        "",
    );
}
#[test]
fn java_0295_enginetest_failureshavecategoriesandsourcenames_2() {
    check(
        "EngineTest#failuresHaveCategoriesAndSourceNames/2",
        "(+ 1 #t)",
        "error",
        "type",
    );
}
#[test]
fn java_0296_enginetest_failureshavecategoriesandsourcenames_4() {
    check(
        "EngineTest#failuresHaveCategoriesAndSourceNames/4",
        "((lambda (x) x))",
        "error",
        "arity",
    );
}
#[test]
fn java_0297_enginetest_failureshavecategoriesandsourcenames_5() {
    check(
        "EngineTest#failuresHaveCategoriesAndSourceNames/5",
        "((lambda (x) x))",
        "error_any",
        "",
    );
}
#[test]
fn java_0298_enginetest_failureshavecategoriesandsourcenames_6() {
    check(
        "EngineTest#failuresHaveCategoriesAndSourceNames/6",
        "missing",
        "error",
        "unbound",
    );
}
#[test]
fn java_0299_enginetest_failureshavecategoriesandsourcenames_7() {
    check(
        "EngineTest#failuresHaveCategoriesAndSourceNames/7",
        "missing",
        "error_any",
        "",
    );
}
#[test]
fn java_0300_enginetest_listandstringprintingpreservesschemedistinctions_1() {
    check(
        "EngineTest#listAndStringPrintingPreservesSchemeDistinctions/1",
        "(list 'hello \"你好\\n\" #f)",
        "write",
        "(hello \"你好\\n\" #f)",
    );
}
#[test]
fn java_0301_enginetest_listandstringprintingpreservesschemedistinctions_2() {
    check(
        "EngineTest#listAndStringPrintingPreservesSchemeDistinctions/2",
        "(car (cdr '(1 2 3)))",
        "write",
        "2",
    );
}
#[test]
fn java_0302_enginetest_duplicateparametersandunsupportedsyntaxarerejected_1() {
    check(
        "EngineTest#duplicateParametersAndUnsupportedSyntaxAreRejected/1",
        "(lambda (x x) x)",
        "error",
        "compile",
    );
}
#[test]
fn java_0303_enginetest_duplicateparametersandunsupportedsyntaxarerejected_2() {
    check(
        "EngineTest#duplicateParametersAndUnsupportedSyntaxAreRejected/2",
        "(lambda (x x) x)",
        "error_any",
        "",
    );
}
#[test]
fn java_0304_enginetest_duplicateparametersandunsupportedsyntaxarerejected_3() {
    check(
        "EngineTest#duplicateParametersAndUnsupportedSyntaxAreRejected/3",
        "#(1 2)",
        "error",
        "compile",
    );
}
#[test]
fn java_0305_enginetest_duplicateparametersandunsupportedsyntaxarerejected_4() {
    check(
        "EngineTest#duplicateParametersAndUnsupportedSyntaxAreRejected/4",
        "#(1 2)",
        "error_any",
        "",
    );
}
#[test]
fn java_0306_enginetest_duplicateparametersandunsupportedsyntaxarerejected_5() {
    check(
        "EngineTest#duplicateParametersAndUnsupportedSyntaxAreRejected/5",
        "#0=",
        "error",
        "reader",
    );
}
#[test]
fn java_0307_enginetest_duplicateparametersandunsupportedsyntaxarerejected_6() {
    check(
        "EngineTest#duplicateParametersAndUnsupportedSyntaxAreRejected/6",
        "#0=",
        "error_any",
        "",
    );
}
#[test]
fn java_0308_enumerationcontracttest_crosstypeprojectionusesthetargetuniverseandpreservesitstype_1()
{
    check(
        "EnumerationContractTest#crossTypeProjectionUsesTheTargetUniverseAndPreservesItsType/1",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define a (make-enumeration '(a b c))) (define b (make-enumeration '(d c a))) (define ca (enum-set-constructor a)) (define cb (enum-set-constructor b)) (define p (enum-set-projection (ca '(a c)) (cb '()))) (list (enum-set->list p) (enum-set->list (enum-set-union p (cb '(c)))) (enum-set=? p (cb '(a c))) (enum-set=? (enum-set-universe p) b) (enum-set-subset? (ca '()) (cb '())) (enum-set=? (ca '()) (cb '())))",
        "write",
        "((c a) (c a) #t #t #f #f)",
    );
}
#[test]
fn java_0309_enumerationcontracttest_crosstypeprojectionusesthetargetuniverseandpreservesitstype_2()
{
    check(
        "EnumerationContractTest#crossTypeProjectionUsesTheTargetUniverseAndPreservesItsType/2",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define a (make-enumeration '(a b))) (define b (make-enumeration '(b a))) (list (enum-set=? a b) (enum-set-subset? a b))",
        "write",
        "(#t #t)",
    );
}
#[test]
fn java_0310_enumerationcontracttest_indexersandconstructorsusethewholeuniverseandcanonicalfirstoccurrenceorder_1()
 {
    check(
        "EnumerationContractTest#indexersAndConstructorsUseTheWholeUniverseAndCanonicalFirstOccurrenceOrder/1",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define u (make-enumeration '(c a c b a))) (define c (enum-set-constructor ((enum-set-constructor u) '()))) (define i (enum-set-indexer (c '(b)))) (list (enum-set->list (enum-set-universe (c '()))) (i 'c) (i 'a) (i 'b) (i 'missing) (i 0) (i #f) (i \"c\") (i '(c)) (enum-set->list (c '(b c b))))",
        "write",
        "((c a b) 0 1 2 #f #f #f #f #f (c b))",
    );
}
#[test]
fn java_0311_enumerationcontracttest_everyprocedurerejectswrongarityandnonsetarguments_3() {
    check(
        "EnumerationContractTest#everyProcedureRejectsWrongArityAndNonSetArguments/3",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define u (make-enumeration '(a))) (define c (enum-set-constructor u)) (define i (enum-set-indexer u)) (list (guard (x ((assertion-violation? x) #t)) (c) #f) (guard (x ((assertion-violation? x) #t)) (c '() '()) #f) (guard (x ((assertion-violation? x) #t)) (i) #f) (guard (x ((assertion-violation? x) #t)) (i 'a 'a) #f))",
        "write",
        "(#t #t #t #t)",
    );
}
#[test]
fn java_0312_enumerationcontracttest_invalidsymbollistsanddifferenttypealgebraraiseassertions_1() {
    check(
        "EnumerationContractTest#invalidSymbolListsAndDifferentTypeAlgebraRaiseAssertions/1 [输入 1]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (make-enumeration #f) #f)",
        "write",
        "#t",
    );
    check(
        "EnumerationContractTest#invalidSymbolListsAndDifferentTypeAlgebraRaiseAssertions/1 [输入 2]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (make-enumeration '(a . b)) #f)",
        "write",
        "#t",
    );
    check(
        "EnumerationContractTest#invalidSymbolListsAndDifferentTypeAlgebraRaiseAssertions/1 [输入 3]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (make-enumeration '(a 1)) #f)",
        "write",
        "#t",
    );
    check(
        "EnumerationContractTest#invalidSymbolListsAndDifferentTypeAlgebraRaiseAssertions/1 [输入 4]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) ((enum-set-constructor (make-enumeration '(a))) '(b)) #f)",
        "write",
        "#t",
    );
    check(
        "EnumerationContractTest#invalidSymbolListsAndDifferentTypeAlgebraRaiseAssertions/1 [输入 5]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) ((enum-set-constructor (make-enumeration '(a))) '(a . b)) #f)",
        "write",
        "#t",
    );
    check(
        "EnumerationContractTest#invalidSymbolListsAndDifferentTypeAlgebraRaiseAssertions/1 [输入 6]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) ((enum-set-constructor (make-enumeration '(a))) '(1)) #f)",
        "write",
        "#t",
    );
    check(
        "EnumerationContractTest#invalidSymbolListsAndDifferentTypeAlgebraRaiseAssertions/1 [输入 7]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (enum-set-member? 1 (make-enumeration '(a))) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0313_enumerationcontracttest_invalidsymbollistsanddifferenttypealgebraraiseassertions_2() {
    check(
        "EnumerationContractTest#invalidSymbolListsAndDifferentTypeAlgebraRaiseAssertions/2 [输入 1]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (enum-set-union (make-enumeration '(a)) (make-enumeration '(a))) #f)",
        "write",
        "#t",
    );
    check(
        "EnumerationContractTest#invalidSymbolListsAndDifferentTypeAlgebraRaiseAssertions/2 [输入 2]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (enum-set-intersection (make-enumeration '(a)) (make-enumeration '(a))) #f)",
        "write",
        "#t",
    );
    check(
        "EnumerationContractTest#invalidSymbolListsAndDifferentTypeAlgebraRaiseAssertions/2 [输入 3]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (enum-set-difference (make-enumeration '(a)) (make-enumeration '(a))) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0314_enumerationcontracttest_invalidsymbollistsanddifferenttypealgebraraiseassertions_3() {
    check(
        "EnumerationContractTest#invalidSymbolListsAndDifferentTypeAlgebraRaiseAssertions/3",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define xs (list 'a)) (set-cdr! xs xs) (guard (c ((assertion-violation? c) #t)) (make-enumeration xs) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0315_enumerationcontracttest_emptyuniversesarefreshtypesbutequalassetsandprojectionkeepsthetargettype_1()
 {
    check(
        "EnumerationContractTest#emptyUniversesAreFreshTypesButEqualAsSetsAndProjectionKeepsTheTargetType/1",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define a (make-enumeration '())) (define b (make-enumeration '())) (define p (enum-set-projection a b)) (list (enum-set->list (enum-set-complement a)) (enum-set->list (enum-set-universe a)) (enum-set->list (enum-set-union p b)) (enum-set->list (enum-set-intersection a a)) (enum-set=? a b) (enum-set-subset? a b) (enum-set-subset? b a) (guard (c ((assertion-violation? c) #t)) (enum-set-union a b) #f))",
        "write",
        "(() () () () #t #t #t #t)",
    );
}
#[test]
fn java_0316_enumerationcontracttest_enumerationmacroscheckunusedbranchesanduncalledbodiesatexpansion_1()
 {
    check(
        "EnumerationContractTest#enumerationMacrosCheckUnusedBranchesAndUncalledBodiesAtExpansion/1 [输入 1]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define-enumeration color (red blue) colors) (if #f (colors missing) 42)",
        "error_any",
        "",
    );
    check(
        "EnumerationContractTest#enumerationMacrosCheckUnusedBranchesAndUncalledBodiesAtExpansion/1 [输入 2]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define-enumeration color (red blue) colors) (lambda () (color missing))",
        "error_any",
        "",
    );
    check(
        "EnumerationContractTest#enumerationMacrosCheckUnusedBranchesAndUncalledBodiesAtExpansion/1 [输入 3]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define-enumeration color (red blue) colors) (lambda () (colors red 1))",
        "error_any",
        "",
    );
    check(
        "EnumerationContractTest#enumerationMacrosCheckUnusedBranchesAndUncalledBodiesAtExpansion/1 [输入 4]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define-enumeration color (red blue) colors) (color)",
        "error_any",
        "",
    );
    check(
        "EnumerationContractTest#enumerationMacrosCheckUnusedBranchesAndUncalledBodiesAtExpansion/1 [输入 5]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define-enumeration color (red blue) colors) (color red blue)",
        "error_any",
        "",
    );
    check(
        "EnumerationContractTest#enumerationMacrosCheckUnusedBranchesAndUncalledBodiesAtExpansion/1 [输入 6]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define-enumeration color (red blue) colors) (colors . red)",
        "error_any",
        "",
    );
    check(
        "EnumerationContractTest#enumerationMacrosCheckUnusedBranchesAndUncalledBodiesAtExpansion/1 [输入 7]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define-enumeration color (red blue) colors) color",
        "error_any",
        "",
    );
    check(
        "EnumerationContractTest#enumerationMacrosCheckUnusedBranchesAndUncalledBodiesAtExpansion/1 [输入 8]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define-enumeration color (red blue) colors) colors",
        "error_any",
        "",
    );
}
#[test]
fn java_0317_enumerationcontracttest_enumerationmacroscheckunusedbranchesanduncalledbodiesatexpansion_3()
 {
    check(
        "EnumerationContractTest#enumerationMacrosCheckUnusedBranchesAndUncalledBodiesAtExpansion/3 [输入 1]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((syntax-violation? c) #t)) (eval '(let () (define-enumeration color (red) colors) (colors bad)) (environment '(rnrs))) #f)",
        "write",
        "#t",
    );
    check(
        "EnumerationContractTest#enumerationMacrosCheckUnusedBranchesAndUncalledBodiesAtExpansion/3 [输入 2]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((syntax-violation? c) #t)) (eval '(let () (define-enumeration color (red) colors) color) (environment '(rnrs))) #f)",
        "write",
        "#t",
    );
    check(
        "EnumerationContractTest#enumerationMacrosCheckUnusedBranchesAndUncalledBodiesAtExpansion/3 [输入 3]",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((syntax-violation? c) #t)) (eval '(let () (define-enumeration color (red) colors) colors) (environment '(rnrs))) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0318_enumerationcontracttest_enumerationdefinitionsarehygienicinnestedbodiesandusesymbolnamesonly_1()
 {
    check(
        "EnumerationContractTest#enumerationDefinitionsAreHygienicInNestedBodiesAndUseSymbolNamesOnly/1",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define-enumeration color (red blue red) colors) (list (let ((red #f)) (color red)) (let ((blue 1)) (enum-set->list (colors blue red))) (let () (define-enumeration color (green) colors) (enum-set->list (colors green))) (enum-set->list (colors red)))",
        "write",
        "(red (red blue) (green) (red))",
    );
}
#[test]
fn java_0319_enumerationcontracttest_enumerationdefinitionsarehygienicinnestedbodiesandusesymbolnamesonly_2()
 {
    check(
        "EnumerationContractTest#enumerationDefinitionsAreHygienicInNestedBodiesAndUseSymbolNamesOnly/2",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define-syntax define-colors (syntax-rules () ((_ name) (define-enumeration member (red blue) name)))) (define-colors colors) (enum-set->list (colors blue red))",
        "write",
        "(red blue)",
    );
}
#[test]
fn java_0320_enumerationtest_constructorsremoveduplicatesandkeepuniverseorder_1() {
    check(
        "EnumerationTest#constructorsRemoveDuplicatesAndKeepUniverseOrder/1",
        "(import (rnrs)) (define e (make-enumeration '(red green red blue))) (define new (enum-set-constructor e)) (define index (enum-set-indexer e)) (list (enum-set->list e) (enum-set->list (new '(blue red red))) (index 'blue) (index 'unknown) (index 3))",
        "write",
        "((red green blue) (red blue) 2 #f #f)",
    );
}
#[test]
fn java_0321_enumerationtest_constructorsremoveduplicatesandkeepuniverseorder_2() {
    check(
        "EnumerationTest#constructorsRemoveDuplicatesAndKeepUniverseOrder/2",
        "(import (rnrs)) (define e (make-enumeration '(a b))) (list (enum-set-member? 'a e) (enum-set-member? 'x e))",
        "write",
        "(#t #f)",
    );
}
#[test]
fn java_0322_enumerationtest_constructorsremoveduplicatesandkeepuniverseorder_3() {
    check(
        "EnumerationTest#constructorsRemoveDuplicatesAndKeepUniverseOrder/3",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) ((enum-set-constructor (make-enumeration '(a))) '(b)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0323_enumerationtest_setalgebraisimmutableandrequiresoneenumerationtype_1() {
    check(
        "EnumerationTest#setAlgebraIsImmutableAndRequiresOneEnumerationType/1",
        "(import (rnrs)) (define e (make-enumeration '(a b c))) (define new (enum-set-constructor e)) (define x (new '(a b))) (define y (new '(b c))) (map enum-set->list (list (enum-set-union x y) (enum-set-intersection x y) (enum-set-difference x y) (enum-set-complement x) x))",
        "write",
        "((a b c) (b) (a) (c) (a b))",
    );
}
#[test]
fn java_0324_enumerationtest_setalgebraisimmutableandrequiresoneenumerationtype_2() {
    check(
        "EnumerationTest#setAlgebraIsImmutableAndRequiresOneEnumerationType/2",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (enum-set-union (make-enumeration '(a)) (make-enumeration '(a))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0325_enumerationtest_crosstypesubsetandequalityincludetheuniverses_1() {
    check(
        "EnumerationTest#crossTypeSubsetAndEqualityIncludeTheUniverses/1",
        "(import (rnrs)) (define a (make-enumeration '(a b))) (define b (make-enumeration '(b a c))) (define c (make-enumeration '(b a))) (list (enum-set-subset? a b) (enum-set-subset? b a) (enum-set=? ((enum-set-constructor a) '()) ((enum-set-constructor b) '())) (enum-set=? a c) (enum-set->list (enum-set-projection a b)))",
        "write",
        "(#t #f #f #t (b a))",
    );
}
#[test]
fn java_0326_enumerationtest_enumerationsyntaxchecksnamesatexpansionandignoreslexicalvaluebindings_1()
 {
    check(
        "EnumerationTest#enumerationSyntaxChecksNamesAtExpansionAndIgnoresLexicalValueBindings/1",
        "(import (rnrs)) (define-enumeration color (red green blue) colors) (list (color red) (enum-set->list (colors blue red blue)) (enum-set->list (colors)) (let ((red 3)) (color red)))",
        "write",
        "(red (red blue) () red)",
    );
}
#[test]
fn java_0327_enumerationtest_enumerationsyntaxchecksnamesatexpansionandignoreslexicalvaluebindings_2()
 {
    check(
        "EnumerationTest#enumerationSyntaxChecksNamesAtExpansionAndIgnoresLexicalValueBindings/2",
        "(import (rnrs)) (define-enumeration color (red blue) colors) (colors red missing)",
        "error_any",
        "",
    );
}
#[test]
fn java_0328_enumerationtest_enumerationsyntaxchecksnamesatexpansionandignoreslexicalvaluebindings_3()
 {
    check(
        "EnumerationTest#enumerationSyntaxChecksNamesAtExpansionAndIgnoresLexicalValueBindings/3",
        "(import (rnrs)) (define-enumeration color (red blue) colors) (colors red missing)",
        "error",
        "syntax",
    );
}
#[test]
fn java_0329_enumerationtest_enumerationsyntaxchecksnamesatexpansionandignoreslexicalvaluebindings_4()
 {
    check(
        "EnumerationTest#enumerationSyntaxChecksNamesAtExpansionAndIgnoresLexicalValueBindings/4",
        "(import (rnrs)) (define-enumeration color (red) colors) (color)",
        "error",
        "syntax",
    );
}
#[test]
fn java_0330_enumerationtest_enumerationsyntaxchecksnamesatexpansionandignoreslexicalvaluebindings_5()
 {
    check(
        "EnumerationTest#enumerationSyntaxChecksNamesAtExpansionAndIgnoresLexicalValueBindings/5",
        "(import (rnrs)) (define-enumeration color (red) colors) (color)",
        "error_any",
        "",
    );
}
#[test]
fn java_0331_enumerationtest_localenumshavefreshidentitiesandlibrarymacroskeepthedefininguniverse_1()
 {
    check(
        "EnumerationTest#localEnumsHaveFreshIdentitiesAndLibraryMacrosKeepTheDefiningUniverse/1",
        "(import (rnrs)) (define (fresh) (define-enumeration e (a b) items) (items a)) (define x (fresh)) (define y (fresh)) (guard (c ((assertion-violation? c) #t)) (enum-set-union x y))",
        "write",
        "#t",
    );
}
#[test]
fn java_0332_enumerationtest_localenumshavefreshidentitiesandlibrarymacroskeepthedefininguniverse_2()
 {
    check(
        "EnumerationTest#localEnumsHaveFreshIdentitiesAndLibraryMacrosKeepTheDefiningUniverse/2",
        "(library (colors) (export color colors) (import (rnrs enums)) (define-enumeration color (red green blue) colors)) (import (rnrs) (colors) (prefix (colors) c:)) (list (c:color red) (enum-set->list (enum-set-union (colors red) (c:colors blue))))",
        "write",
        "(red (red blue))",
    );
}
#[test]
fn java_0333_enumerationtest_emptyenumerationssupportallsetoperations_1() {
    check(
        "EnumerationTest#emptyEnumerationsSupportAllSetOperations/1",
        "(import (rnrs)) (define-enumeration empty () empty-set) (define e (empty-set)) (list (enum-set->list e) (enum-set->list (enum-set-complement e)) (enum-set->list (enum-set-universe e)) (enum-set-subset? e e) (enum-set=? e e))",
        "write",
        "(() () () #t #t)",
    );
}
#[test]
fn java_0334_evalconditiontest_exportedvariablesandmacrosarecheckedintheevalcontext_1() {
    check(
        "EvalConditionTest#exportedVariablesAndMacrosAreCheckedInTheEvalContext/1",
        "(library (eval check) (export n assign) (import (rnrs)) (define n 1) (define-syntax assign (syntax-rules () ((_ target) (set! target 42))))) (import (rnrs) (rnrs eval)) (define env (environment '(rnrs) '(eval check))) (define (check form) (guard (c (else (list (assertion-violation? c) (syntax-violation? c)))) (eval form env))) (list (check '(set! n 2)) (check '(assign n)) (check '(assign +)))",
        "write",
        "((#t #f) (#t #f) (#t #f))",
    );
}
#[test]
fn java_0335_evalconditiontest_localassignmentsandmutationthroughimportedobjectsremainlegal_5() {
    check(
        "EvalConditionTest#localAssignmentsAndMutationThroughImportedObjectsRemainLegal/5",
        "(library (eval mutable) (export cell bump!) (import (rnrs)) (define cell (vector 1)) (define n 1) (define (bump!) (set! n (+ n 1)) n)) (import (rnrs) (rnrs eval)) (eval '(begin (vector-set! cell 0 42) (list (vector-ref cell 0) (bump!))) (environment '(rnrs) '(eval mutable)))",
        "write",
        "(42 2)",
    );
}
#[test]
fn java_0336_evalconditiontest_syntaxerrorskeepsyntaxconditionsandoriginalforms_2() {
    check(
        "EvalConditionTest#syntaxErrorsKeepSyntaxConditionsAndOriginalForms/2",
        "(import (rnrs) (rnrs eval)) (guard (c ((syntax-violation? c) (syntax-violation-form c))) (eval '(if #t) (environment '(rnrs))))",
        "write",
        "(if #t)",
    );
}
#[test]
fn java_0337_evalconditiontest_transformercompilationhasitsownsyntaxcontext_2() {
    check(
        "EvalConditionTest#transformerCompilationHasItsOwnSyntaxContext/2",
        "(import (rnrs)) (set! + 2)",
        "error_any",
        "",
    );
}
#[test]
fn java_0338_evalconditiontest_transformercompilationhasitsownsyntaxcontext_3() {
    check(
        "EvalConditionTest#transformerCompilationHasItsOwnSyntaxContext/3",
        "(import (rnrs)) (set! + 2)",
        "error",
        "compile",
    );
}
#[test]
fn java_0339_evalconditiontest_nestedevalandreportenvironmentsuseassertionsandremainreusable_2() {
    check(
        "EvalConditionTest#nestedEvalAndReportEnvironmentsUseAssertionsAndRemainReusable/2",
        "(import (rnrs) (rnrs eval) (rnrs r5rs)) (guard (c (else (list (assertion-violation? c) (syntax-violation? c)))) (eval '(set! car #f) (scheme-report-environment 5)))",
        "write",
        "(#t #f)",
    );
}
#[test]
fn java_0340_evalconditiontest_nestedevalandreportenvironmentsuseassertionsandremainreusable_3() {
    check(
        "EvalConditionTest#nestedEvalAndReportEnvironmentsUseAssertionsAndRemainReusable/3",
        "(import (rnrs) (rnrs eval)) (define env (environment '(rnrs))) (define rejected (guard (c ((assertion-violation? c) #t)) (eval '(set! + 2) env))) (list rejected (eval '(+ 40 2) env))",
        "write",
        "(#t 42)",
    );
}
#[test]
fn java_0341_evaltest_evalusesonlyexplicitimportsandrespectsimporttransformations_1() {
    check(
        "EvalTest#evalUsesOnlyExplicitImportsAndRespectsImportTransformations/1",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (eval '(+ 1 2) (environment '(rnrs base)))",
        "write",
        "3",
    );
}
#[test]
fn java_0342_evaltest_evalusesonlyexplicitimportsandrespectsimporttransformations_2() {
    check(
        "EvalTest#evalUsesOnlyExplicitImportsAndRespectsImportTransformations/2",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (eval '(sum 3 4) (environment '(rename (only (rnrs base) +) (+ sum))))",
        "write",
        "7",
    );
}
#[test]
fn java_0343_evaltest_evalusesonlyexplicitimportsandrespectsimporttransformations_3() {
    check(
        "EvalTest#evalUsesOnlyExplicitImportsAndRespectsImportTransformations/3",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define secret 99) (guard (c ((syntax-violation? c) #t)) (eval 'secret (environment '(rnrs base))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0344_evaltest_evalusesonlyexplicitimportsandrespectsimporttransformations_4() {
    check(
        "EvalTest#evalUsesOnlyExplicitImportsAndRespectsImportTransformations/4",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((syntax-violation? c) #t)) (eval '(display 1) (environment '(rnrs base))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0345_evaltest_evalusesonlyexplicitimportsandrespectsimporttransformations_5() {
    check(
        "EvalTest#evalUsesOnlyExplicitImportsAndRespectsImportTransformations/5",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (eval 2 (environment))",
        "write",
        "2",
    );
}
#[test]
fn java_0346_evaltest_evalcompilesexpressionsandrejectsdefinitionsandassignmentstoimports_1() {
    check(
        "EvalTest#evalCompilesExpressionsAndRejectsDefinitionsAndAssignmentsToImports/1",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((syntax-violation? c) #t)) (eval '(define x 1) (environment '(rnrs))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0347_evaltest_evalcompilesexpressionsandrejectsdefinitionsandassignmentstoimports_2() {
    check(
        "EvalTest#evalCompilesExpressionsAndRejectsDefinitionsAndAssignmentsToImports/2",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) (not (syntax-violation? c)))) (eval '(set! + 2) (environment '(rnrs))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0348_evaltest_evalcompilesexpressionsandrejectsdefinitionsandassignmentstoimports_3() {
    check(
        "EvalTest#evalCompilesExpressionsAndRejectsDefinitionsAndAssignmentsToImports/3",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (eval '((lambda () (define x 1) (set! x 3) x)) (environment '(rnrs)))",
        "write",
        "3",
    );
}
#[test]
fn java_0349_evaltest_evalcompilesexpressionsandrejectsdefinitionsandassignmentstoimports_4() {
    check(
        "EvalTest#evalCompilesExpressionsAndRejectsDefinitionsAndAssignmentsToImports/4",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((syntax-violation? c) #t)) (eval '(if #t) (environment '(rnrs))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0350_evaltest_evalcompilesexpressionsandrejectsdefinitionsandassignmentstoimports_5() {
    check(
        "EvalTest#evalCompilesExpressionsAndRejectsDefinitionsAndAssignmentsToImports/5",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define expr '(if #t)) (guard (c ((syntax-violation? c) (eq? expr (syntax-violation-form c)))) (eval expr (environment '(rnrs))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0351_evaltest_evalpropagatesmultiplevaluesandexceptionsthroughthecallingvm_1() {
    check(
        "EvalTest#evalPropagatesMultipleValuesAndExceptionsThroughTheCallingVm/1",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (let-values (((a b) (eval '(values 7 8) (environment '(rnrs))))) (list a b))",
        "write",
        "(7 8)",
    );
}
#[test]
fn java_0352_evaltest_evalpropagatesmultiplevaluesandexceptionsthroughthecallingvm_2() {
    check(
        "EvalTest#evalPropagatesMultipleValuesAndExceptionsThroughTheCallingVm/2",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((eq? c 'sentinel) 'caught)) (eval '(raise 'sentinel) (environment '(rnrs))))",
        "write",
        "caught",
    );
}
#[test]
fn java_0353_evaltest_evalpropagatesmultiplevaluesandexceptionsthroughthecallingvm_3() {
    check(
        "EvalTest#evalPropagatesMultipleValuesAndExceptionsThroughTheCallingVm/3",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (eval '(car 1) (environment '(rnrs))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0354_evaltest_evalpropagatesmultiplevaluesandexceptionsthroughthecallingvm_4() {
    check(
        "EvalTest#evalPropagatesMultipleValuesAndExceptionsThroughTheCallingVm/4",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (eval '(eval '(+ 1 2) (environment '(rnrs base))) (environment '(rnrs) '(rnrs eval))) (eval '(procedure? eval) (environment '(rnrs) '(rnrs eval)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0355_evaltest_exportedmacrosworkindynamicenvironmentswithprivatestate_1() {
    check(
        "EvalTest#exportedMacrosWorkInDynamicEnvironmentsWithPrivateState/1",
        "(library (macros) (export plus-secret) (import (rnrs)) (define n 11) (define-syntax plus-secret (syntax-rules () ((_ x) (+ n x))))) (import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (eval '(let ((n 999) (+ #f)) (plus-secret 2)) (environment '(rnrs) '(macros)))",
        "write",
        "13",
    );
}
#[test]
fn java_0356_evaltest_continuationscapturedinsideevalreenterthecallingframesandwindchain_1() {
    check(
        "EvalTest#continuationsCapturedInsideEvalReenterTheCallingFramesAndWindChain/1",
        "(library (state) (export save! get) (import (rnrs)) (define saved #f) (define (save! k) (set! saved k)) (define (get) saved)) (import (rnrs) (rnrs eval) (state)) (define phase 0) (define trace '()) (let ((answer (dynamic-wind (lambda () (set! trace (cons 'in trace))) (lambda () (eval '(call/cc (lambda (k) (save! k) 7)) (environment '(rnrs) '(state)))) (lambda () (set! trace (cons 'out trace)))))) (if (= phase 0) (begin (set! phase 1) ((get) 9)) (list answer (reverse trace))))",
        "write",
        "(9 (in out in out))",
    );
}
#[test]
fn java_0357_evaltest_evalcannotescapetheinstructionbudgetorcancellation_3() {
    check(
        "EvalTest#evalCannotEscapeTheInstructionBudgetOrCancellation/3",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (eval '(let loop ((n 100000)) (if (= n 0) n (loop (- n 1)))) (environment '(rnrs)))",
        "write",
        "0",
    );
}
#[test]
fn java_0358_evaltest_cyclicdatumsandruntimeobjectsarerejectedwithoutjavarecursion_1() {
    check(
        "EvalTest#cyclicDatumsAndRuntimeObjectsAreRejectedWithoutJavaRecursion/1",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define expression (list '+ 1)) (set-cdr! (cdr expression) expression) (guard (c ((syntax-violation? c) #t)) (eval expression (environment '(rnrs))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0359_evaltest_cyclicdatumsandruntimeobjectsarerejectedwithoutjavarecursion_2() {
    check(
        "EvalTest#cyclicDatumsAndRuntimeObjectsAreRejectedWithoutJavaRecursion/2",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (eval (current-output-port) (environment '(rnrs))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0360_evaltest_cyclicdatumsandruntimeobjectsarerejectedwithoutjavarecursion_3() {
    check(
        "EvalTest#cyclicDatumsAndRuntimeObjectsAreRejectedWithoutJavaRecursion/3",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (eval 1 'not-an-environment))",
        "write",
        "#t",
    );
}
#[test]
fn java_0361_evaltest_repeatedcompilationdoesnotmutateenvironmentbindings_1() {
    check(
        "EvalTest#repeatedCompilationDoesNotMutateEnvironmentBindings/1",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (define env (environment '(rnrs))) (list (eval '(+ 1 2) env) (eval '((lambda () (define private 7) private)) env) (guard (c ((syntax-violation? c) #t)) (eval 'private env)))",
        "write",
        "(3 7 #t)",
    );
}
#[test]
fn java_0362_evaltest_repeatedcompilationdoesnotmutateenvironmentbindings_2() {
    check(
        "EvalTest#repeatedCompilationDoesNotMutateEnvironmentBindings/2",
        "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (environment '(missing)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0363_evaltest_nullenvironmentcontainssyntaxbutnoprocedures_1() {
    check(
        "EvalTest#nullEnvironmentContainsSyntaxButNoProcedures/1",
        "(import (rnrs) (rnrs eval) (rnrs r5rs)) ((eval '(lambda (x) x) (null-environment 5)) 7)",
        "write",
        "7",
    );
}
#[test]
fn java_0364_evaltest_nullenvironmentcontainssyntaxbutnoprocedures_2() {
    check(
        "EvalTest#nullEnvironmentContainsSyntaxButNoProcedures/2",
        "(import (rnrs) (rnrs eval) (rnrs r5rs)) (eval '(quote (a b)) (null-environment 5))",
        "write",
        "(a b)",
    );
}
#[test]
fn java_0365_evaltest_nullenvironmentcontainssyntaxbutnoprocedures_3() {
    check(
        "EvalTest#nullEnvironmentContainsSyntaxButNoProcedures/3",
        "(import (rnrs) (rnrs eval) (rnrs r5rs)) (guard (c ((syntax-violation? c) #t)) (eval '(+ 1 2) (null-environment 5)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0366_evaltest_reportenvironmentcontainscompatibilityproceduresanddelay_1() {
    check(
        "EvalTest#reportEnvironmentContainsCompatibilityProceduresAndDelay/1",
        "(import (rnrs) (rnrs eval) (rnrs r5rs)) (eval '(list (force (delay (+ 2 3))) (exact->inexact 2)) (scheme-report-environment 5))",
        "write",
        "(5 2.0)",
    );
}
#[test]
fn java_0367_evaltest_reportenvironmentcontainscompatibilityproceduresanddelay_2() {
    check(
        "EvalTest#reportEnvironmentContainsCompatibilityProceduresAndDelay/2",
        "(import (rnrs) (rnrs eval) (rnrs r5rs)) (eval '(eval '(+ 1 2) (scheme-report-environment 5)) (scheme-report-environment 5))",
        "write",
        "3",
    );
}
#[test]
fn java_0368_evaltest_reportenvironmentdoesnotexposeneworremovedinterfaces_1() {
    check(
        "EvalTest#reportEnvironmentDoesNotExposeNewOrRemovedInterfaces/1 [输入 1]",
        "(import (rnrs) (rnrs eval) (rnrs r5rs)) (guard (c ((syntax-violation? c) #t)) (eval 'environment (scheme-report-environment 5)))",
        "write",
        "#t",
    );
    check(
        "EvalTest#reportEnvironmentDoesNotExposeNewOrRemovedInterfaces/1 [输入 2]",
        "(import (rnrs) (rnrs eval) (rnrs r5rs)) (guard (c ((syntax-violation? c) #t)) (eval 'raise (scheme-report-environment 5)))",
        "write",
        "#t",
    );
    check(
        "EvalTest#reportEnvironmentDoesNotExposeNewOrRemovedInterfaces/1 [输入 3]",
        "(import (rnrs) (rnrs eval) (rnrs r5rs)) (guard (c ((syntax-violation? c) #t)) (eval 'vector-map (scheme-report-environment 5)))",
        "write",
        "#t",
    );
    check(
        "EvalTest#reportEnvironmentDoesNotExposeNewOrRemovedInterfaces/1 [输入 4]",
        "(import (rnrs) (rnrs eval) (rnrs r5rs)) (guard (c ((syntax-violation? c) #t)) (eval 'load (scheme-report-environment 5)))",
        "write",
        "#t",
    );
    check(
        "EvalTest#reportEnvironmentDoesNotExposeNewOrRemovedInterfaces/1 [输入 5]",
        "(import (rnrs) (rnrs eval) (rnrs r5rs)) (guard (c ((syntax-violation? c) #t)) (eval 'interaction-environment (scheme-report-environment 5)))",
        "write",
        "#t",
    );
    check(
        "EvalTest#reportEnvironmentDoesNotExposeNewOrRemovedInterfaces/1 [输入 6]",
        "(import (rnrs) (rnrs eval) (rnrs r5rs)) (guard (c ((syntax-violation? c) #t)) (eval 'transcript-on (scheme-report-environment 5)))",
        "write",
        "#t",
    );
    check(
        "EvalTest#reportEnvironmentDoesNotExposeNewOrRemovedInterfaces/1 [输入 7]",
        "(import (rnrs) (rnrs eval) (rnrs r5rs)) (guard (c ((syntax-violation? c) #t)) (eval 'char-ready? (scheme-report-environment 5)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0369_evaltest_reportversionsmustbeexactlyfiveandarityischecked_1() {
    check(
        "EvalTest#reportVersionsMustBeExactlyFiveAndArityIsChecked/1 [输入 1]",
        "(import (rnrs) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (scheme-report-environment 4))",
        "write",
        "#t",
    );
    check(
        "EvalTest#reportVersionsMustBeExactlyFiveAndArityIsChecked/1 [输入 2]",
        "(import (rnrs) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (scheme-report-environment 6))",
        "write",
        "#t",
    );
    check(
        "EvalTest#reportVersionsMustBeExactlyFiveAndArityIsChecked/1 [输入 3]",
        "(import (rnrs) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (scheme-report-environment 5.0))",
        "write",
        "#t",
    );
    check(
        "EvalTest#reportVersionsMustBeExactlyFiveAndArityIsChecked/1 [输入 4]",
        "(import (rnrs) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (scheme-report-environment #t))",
        "write",
        "#t",
    );
    check(
        "EvalTest#reportVersionsMustBeExactlyFiveAndArityIsChecked/1 [输入 5]",
        "(import (rnrs) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (scheme-report-environment 'five))",
        "write",
        "#t",
    );
}
#[test]
fn java_0370_evaltest_reportversionsmustbeexactlyfiveandarityischecked_2() {
    check(
        "EvalTest#reportVersionsMustBeExactlyFiveAndArityIsChecked/2",
        "(import (rnrs r5rs)) (null-environment)",
        "error",
        "arity",
    );
}
#[test]
fn java_0371_evaltest_reportversionsmustbeexactlyfiveandarityischecked_3() {
    check(
        "EvalTest#reportVersionsMustBeExactlyFiveAndArityIsChecked/3",
        "(import (rnrs r5rs)) (null-environment)",
        "error_any",
        "",
    );
}
#[test]
fn java_0372_evaltest_compatibilitymutatorsworkandimportedprocedurebindingsstayreadonly_1() {
    check(
        "EvalTest#compatibilityMutatorsWorkAndImportedProcedureBindingsStayReadOnly/1",
        "(import (rnrs) (rnrs eval) (rnrs r5rs)) (eval '(let ((p (list 1))) (set-car! p 9) p) (scheme-report-environment 5))",
        "write",
        "(9)",
    );
}
#[test]
fn java_0373_evaltest_compatibilitymutatorsworkandimportedprocedurebindingsstayreadonly_2() {
    check(
        "EvalTest#compatibilityMutatorsWorkAndImportedProcedureBindingsStayReadOnly/2",
        "(import (rnrs) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) (not (syntax-violation? c)))) (eval '(set! car #f) (scheme-report-environment 5)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0374_exactaxisexponentiationtest_hugerationalphasesretaintheirperiodonbothimaginaryaxes_1()
{
    check(
        "ExactAxisExponentiationTest#hugeRationalPhasesRetainTheirPeriodOnBothImaginaryAxes/1 [输入 1]",
        "(import (rnrs)) (expt (make-rectangular 0 -1) (/ (* -1 (expt 10 400)) 3))",
        "components:relative",
        "-0.5,0.8660254037844386",
    );
    check(
        "ExactAxisExponentiationTest#hugeRationalPhasesRetainTheirPeriodOnBothImaginaryAxes/1 [输入 2]",
        "(import (rnrs)) (expt (make-rectangular 0 -1) (/ (* 1 (expt 10 400)) 3))",
        "components:relative",
        "-0.5,-0.8660254037844386",
    );
    check(
        "ExactAxisExponentiationTest#hugeRationalPhasesRetainTheirPeriodOnBothImaginaryAxes/1 [输入 3]",
        "(import (rnrs)) (expt (make-rectangular 0 1) (/ (* -1 (expt 10 400)) 3))",
        "components:relative",
        "-0.5,-0.8660254037844386",
    );
    check(
        "ExactAxisExponentiationTest#hugeRationalPhasesRetainTheirPeriodOnBothImaginaryAxes/1 [输入 4]",
        "(import (rnrs)) (expt (make-rectangular 0 1) (/ (* 1 (expt 10 400)) 3))",
        "components:relative",
        "-0.5,0.8660254037844386",
    );
}
#[test]
fn java_0375_exactaxisexponentiationtest_exactoffsetssurvivelargephasereduction_1() {
    check(
        "ExactAxisExponentiationTest#exactOffsetsSurviveLargePhaseReduction/1",
        "(import (rnrs)) (expt +i (/ (+ (expt 10 400) 1) 3))",
        "components:relative",
        "-0.8660254037844386,0.5",
    );
}
#[test]
fn java_0376_exactaxisexponentiationtest_exactoffsetssurvivelargephasereduction_2() {
    check(
        "ExactAxisExponentiationTest#exactOffsetsSurviveLargePhaseReduction/2",
        "(import (rnrs)) (expt +i (/ (- (expt 10 400) 6) 3))",
        "components:relative",
        "0.5,-0.8660254037844386",
    );
}
#[test]
fn java_0377_exactaxisexponentiationtest_imaginaryaxeswithcomplexexponentskeepprincipalradiiandexactphases_1()
 {
    check(
        "ExactAxisExponentiationTest#imaginaryAxesWithComplexExponentsKeepPrincipalRadiiAndExactPhases/1 [输入 1]",
        "(import (rnrs)) (expt (make-rectangular 0 -1) (make-rectangular (/ (expt 10 400) 3) 1))",
        "components:relative",
        "-2.4052386904826757,-4.165995616246427",
    );
    check(
        "ExactAxisExponentiationTest#imaginaryAxesWithComplexExponentsKeepPrincipalRadiiAndExactPhases/1 [输入 2]",
        "(import (rnrs)) (expt (make-rectangular 0 1) (make-rectangular (/ (expt 10 400) 3) 1))",
        "components:relative",
        "-0.10393978817538096,0.18002899404770664",
    );
}
#[test]
fn java_0378_exactaxisexponentiationtest_imaginaryaxeswithcomplexexponentskeepprincipalradiiandexactphases_2()
 {
    check(
        "ExactAxisExponentiationTest#imaginaryAxesWithComplexExponentsKeepPrincipalRadiiAndExactPhases/2",
        "(import (rnrs)) (expt -1 (make-rectangular (/ (+ (expt 10 400) 2) 2) 1))",
        "components:relative",
        "-0.04321391826377226,0",
    );
}
#[test]
fn java_0379_exactaxisexponentiationtest_scaledimaginarybaseskeepfinitefractionalresults_1() {
    check(
        "ExactAxisExponentiationTest#scaledImaginaryBasesKeepFiniteFractionalResults/1 [输入 1]",
        "(import (rnrs)) (expt (make-rectangular 0 (* -1 (expt 10 -800))) 1/4)",
        "components:relative",
        "9.238795325112867E-201,-3.8268343236508976E-201",
    );
    check(
        "ExactAxisExponentiationTest#scaledImaginaryBasesKeepFiniteFractionalResults/1 [输入 2]",
        "(import (rnrs)) (expt (make-rectangular 0 (* 1 (expt 10 -800))) 1/4)",
        "components:relative",
        "9.238795325112867E-201,3.8268343236508976E-201",
    );
    check(
        "ExactAxisExponentiationTest#scaledImaginaryBasesKeepFiniteFractionalResults/1 [输入 3]",
        "(import (rnrs)) (expt (make-rectangular 0 (* -1 (expt 10 800))) 1/4)",
        "components:relative",
        "9.238795325112866E199,-3.8268343236508975E199",
    );
    check(
        "ExactAxisExponentiationTest#scaledImaginaryBasesKeepFiniteFractionalResults/1 [输入 4]",
        "(import (rnrs)) (expt (make-rectangular 0 (* 1 (expt 10 800))) 1/4)",
        "components:relative",
        "9.238795325112866E199,3.8268343236508975E199",
    );
}
#[test]
fn java_0380_exactaxisexponentiationtest_scaledimaginarybaseskeepfinitefractionalresults_2() {
    check(
        "ExactAxisExponentiationTest#scaledImaginaryBasesKeepFiniteFractionalResults/2",
        "(import (rnrs)) (expt (make-rectangular 0 (expt 10 400)) 0.5+0.25i)",
        "components:relative",
        "9.211560608868862E198,-6.689191601986819E199",
    );
}
#[test]
fn java_0381_exactaxisexponentiationtest_infiniteradiusretainsfiniteoffaxiscomponents_1() {
    check(
        "ExactAxisExponentiationTest#infiniteRadiusRetainsFiniteOffAxisComponents/1",
        "(import (rnrs)) (let ((n (expt 10 400))) (expt (- (* n n)) (+ 1/2 (/ 1 n))))",
        "components:relative",
        "-3.141592653589793,Infinity",
    );
}
#[test]
fn java_0382_exactaxisexponentiationtest_infiniteradiusretainsfiniteoffaxiscomponents_2() {
    check(
        "ExactAxisExponentiationTest#infiniteRadiusRetainsFiniteOffAxisComponents/2",
        "(import (rnrs)) (let ((n (expt 10 400))) (expt (/ -1 (* n n)) (+ -1/2 (/ 1 n))))",
        "components:relative",
        "3.141592653589793,-Infinity",
    );
}
#[test]
fn java_0383_exactaxisexponentiationtest_infiniteradiusretainsfiniteoffaxiscomponents_3() {
    check(
        "ExactAxisExponentiationTest#infiniteRadiusRetainsFiniteOffAxisComponents/3",
        "(import (rnrs)) (let ((n (expt 10 800))) (expt (- n) (+ 1 (/ 1 n))))",
        "components:relative",
        "-Infinity,-3.141592653589793",
    );
}
#[test]
fn java_0384_exactaxisexponentiationtest_infiniteradiusretainsfiniteoffaxiscomponents_4() {
    check(
        "ExactAxisExponentiationTest#infiniteRadiusRetainsFiniteOffAxisComponents/4",
        "(import (rnrs)) (let ((n (expt 10 400))) (expt (make-rectangular 0 n) (+ 1 (/ 1 n))))",
        "components:relative",
        "-1.5707963267948966,Infinity",
    );
}
#[test]
fn java_0385_exactaxisexponentiationtest_overflowedradiuscanstillproducetwofinitecomponents_1() {
    check(
        "ExactAxisExponentiationTest#overflowedRadiusCanStillProduceTwoFiniteComponents/1",
        "(import (rnrs)) (expt (- (expt 2 4097)) 1/4)",
        "components:relative",
        "1.511673712831934E308,1.511673712831934E308",
    );
}
#[test]
fn java_0386_exactaxisexponentiationtest_subnormalphasedistancesretainprecisionafterscaling_1() {
    check(
        "ExactAxisExponentiationTest#subnormalPhaseDistancesRetainPrecisionAfterScaling/1 [输入 1]",
        "(import (rnrs)) (expt (- (expt 10 400)) (+ 1/2 (expt 10 -309)))",
        "components:relative",
        "-3.141592653589793E-109,1.0E200",
    );
    check(
        "ExactAxisExponentiationTest#subnormalPhaseDistancesRetainPrecisionAfterScaling/1 [输入 2]",
        "(import (rnrs)) (expt (- (expt 10 400)) (+ 1/2 (expt 10 -310)))",
        "components:relative",
        "-3.141592653589793E-110,1.0E200",
    );
    check(
        "ExactAxisExponentiationTest#subnormalPhaseDistancesRetainPrecisionAfterScaling/1 [输入 3]",
        "(import (rnrs)) (expt (- (expt 10 400)) (+ 1/2 (expt 10 -320)))",
        "components:relative",
        "-3.141592653589793E-120,1.0E200",
    );
    check(
        "ExactAxisExponentiationTest#subnormalPhaseDistancesRetainPrecisionAfterScaling/1 [输入 4]",
        "(import (rnrs)) (expt (- (expt 10 400)) (+ 1/2 (expt 10 -323)))",
        "components:relative",
        "-3.141592653589793E-123,1.0E200",
    );
    check(
        "ExactAxisExponentiationTest#subnormalPhaseDistancesRetainPrecisionAfterScaling/1 [输入 5]",
        "(import (rnrs)) (expt (- (expt 10 400)) (+ 1/2 (expt 10 -324)))",
        "components:relative",
        "-3.141592653589793E-124,1.0E200",
    );
    check(
        "ExactAxisExponentiationTest#subnormalPhaseDistancesRetainPrecisionAfterScaling/1 [输入 6]",
        "(import (rnrs)) (expt (- (expt 10 400)) (+ 1/2 (expt 10 -325)))",
        "components:relative",
        "-3.141592653589793E-125,1.0E200",
    );
    check(
        "ExactAxisExponentiationTest#subnormalPhaseDistancesRetainPrecisionAfterScaling/1 [输入 7]",
        "(import (rnrs)) (expt (- (expt 10 400)) (+ 1/2 (expt 10 -400)))",
        "components:relative",
        "-3.141592653589793E-200,1.0E200",
    );
}
#[test]
fn java_0387_exactaxisexponentiationtest_exactaxiszerosremainzeroswhentheothercomponentoverflows_1()
{
    check(
        "ExactAxisExponentiationTest#exactAxisZerosRemainZerosWhenTheOtherComponentOverflows/1",
        "(import (rnrs)) (expt (- (expt 10 800)) 1/2)",
        "components:relative",
        "0,Infinity",
    );
}
#[test]
fn java_0388_exactaxisexponentiationtest_exactaxiszerosremainzeroswhentheothercomponentoverflows_2()
{
    check(
        "ExactAxisExponentiationTest#exactAxisZerosRemainZerosWhenTheOtherComponentOverflows/2",
        "(import (rnrs)) (expt (make-rectangular 0 (expt 10 800)) 1.0)",
        "components:relative",
        "0,Infinity",
    );
}
#[test]
fn java_0389_exactaxisexponentiationtest_exactaxiszerosremainzeroswhentheothercomponentoverflows_3()
{
    check(
        "ExactAxisExponentiationTest#exactAxisZerosRemainZerosWhenTheOtherComponentOverflows/3",
        "(import (rnrs)) (expt (make-rectangular 0 (expt 10 400)) 2.0)",
        "components:relative",
        "-Infinity,0",
    );
}
#[test]
fn java_0390_exactaxisexponentiationtest_exactaxiszerosremainzeroswhentheothercomponentoverflows_4()
{
    check(
        "ExactAxisExponentiationTest#exactAxisZerosRemainZerosWhenTheOtherComponentOverflows/4",
        "(import (rnrs)) (expt (make-rectangular 0 (expt 10 400)) 3.0)",
        "components:relative",
        "0,-Infinity",
    );
}
#[test]
fn java_0391_exactaxisexponentiationtest_exactintegerbudgetsandinexactbranchcutskeeptheircontracts_1()
 {
    check(
        "ExactAxisExponentiationTest#exactIntegerBudgetsAndInexactBranchCutsKeepTheirContracts/1",
        "(import (rnrs)) (list (expt +i 1) (expt +i -1) (expt +i 2))",
        "write",
        "(0+1i 0-1i -1)",
    );
}
#[test]
fn java_0392_exactaxisexponentiationtest_exactintegerbudgetsandinexactbranchcutskeeptheircontracts_2()
 {
    check(
        "ExactAxisExponentiationTest#exactIntegerBudgetsAndInexactBranchCutsKeepTheirContracts/2",
        "(import (rnrs)) (expt +i 65537)",
        "error",
        "restriction",
    );
}
#[test]
fn java_0393_exactaxisexponentiationtest_exactintegerbudgetsandinexactbranchcutskeeptheircontracts_3()
 {
    check(
        "ExactAxisExponentiationTest#exactIntegerBudgetsAndInexactBranchCutsKeepTheirContracts/3",
        "(import (rnrs)) (expt +i 65537)",
        "error_any",
        "",
    );
}
#[test]
fn java_0394_exactaxisexponentiationtest_exactintegerbudgetsandinexactbranchcutskeeptheircontracts_4()
 {
    check(
        "ExactAxisExponentiationTest#exactIntegerBudgetsAndInexactBranchCutsKeepTheirContracts/4",
        "(import (rnrs)) (and (< (imag-part (expt -4.0-0.0i 0.5)) 0) (> (imag-part (expt -4.0+0.0i 0.5)) 0))",
        "write",
        "#t",
    );
}
#[test]
fn java_0395_exactcomplexrangetest_hugeandtinycomplexrootskeepbothfinitecomponents_1() {
    check(
        "ExactComplexRangeTest#hugeAndTinyComplexRootsKeepBothFiniteComponents/1 [输入 1]",
        "(import (rnrs)) (let ((scale (expt 10 -400))) (sqrt (make-rectangular scale scale)))",
        "float:real-part:ulp3",
        "1.09868411346781E-200",
    );
    check(
        "ExactComplexRangeTest#hugeAndTinyComplexRootsKeepBothFiniteComponents/1 [输入 2]",
        "(import (rnrs)) (let ((scale (expt 10 400))) (sqrt (make-rectangular scale scale)))",
        "float:real-part:ulp3",
        "1.09868411346781E200",
    );
}
#[test]
fn java_0396_exactcomplexrangetest_hugeandtinycomplexrootskeepbothfinitecomponents_2() {
    check(
        "ExactComplexRangeTest#hugeAndTinyComplexRootsKeepBothFiniteComponents/2 [输入 1]",
        "(import (rnrs)) (let ((scale (expt 10 -400))) (sqrt (make-rectangular scale scale)))",
        "float:imag-part:ulp3",
        "4.550898605622273E-201",
    );
    check(
        "ExactComplexRangeTest#hugeAndTinyComplexRootsKeepBothFiniteComponents/2 [输入 2]",
        "(import (rnrs)) (let ((scale (expt 10 400))) (sqrt (make-rectangular scale scale)))",
        "float:imag-part:ulp3",
        "4.550898605622273E199",
    );
}
#[test]
fn java_0397_exactcomplexrangetest_rootsacrossbinaryboundariespreservequadrantsandoutputrange_1() {
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 1]",
        "(import (rnrs)) (let ((scale (expt 2 -2200))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:real-part:ulp3",
        "0.0",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 2]",
        "(import (rnrs)) (let ((scale (expt 2 -2200))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:real-part:ulp3",
        "0.0",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 3]",
        "(import (rnrs)) (let ((scale (expt 2 -2148))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:real-part:ulp3",
        "9.9E-324",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 4]",
        "(import (rnrs)) (let ((scale (expt 2 -2148))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:real-part:ulp3",
        "9.9E-324",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 5]",
        "(import (rnrs)) (let ((scale (expt 2 -2046))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:real-part:ulp3",
        "2.2250738585072014E-308",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 6]",
        "(import (rnrs)) (let ((scale (expt 2 -2046))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:real-part:ulp3",
        "2.2250738585072014E-308",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 7]",
        "(import (rnrs)) (let ((scale (expt 2 -1024))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:real-part:ulp3",
        "1.4916681462400413E-154",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 8]",
        "(import (rnrs)) (let ((scale (expt 2 -1024))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:real-part:ulp3",
        "1.4916681462400413E-154",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 9]",
        "(import (rnrs)) (let ((scale (expt 2 -2))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:real-part:ulp3",
        "1.0",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 10]",
        "(import (rnrs)) (let ((scale (expt 2 -2))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:real-part:ulp3",
        "1.0",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 11]",
        "(import (rnrs)) (let ((scale (expt 2 0))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:real-part:ulp3",
        "2.0",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 12]",
        "(import (rnrs)) (let ((scale (expt 2 0))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:real-part:ulp3",
        "2.0",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 13]",
        "(import (rnrs)) (let ((scale (expt 2 2))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:real-part:ulp3",
        "4.0",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 14]",
        "(import (rnrs)) (let ((scale (expt 2 2))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:real-part:ulp3",
        "4.0",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 15]",
        "(import (rnrs)) (let ((scale (expt 2 1024))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:real-part:ulp3",
        "2.6815615859885194E154",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 16]",
        "(import (rnrs)) (let ((scale (expt 2 1024))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:real-part:ulp3",
        "2.6815615859885194E154",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 17]",
        "(import (rnrs)) (let ((scale (expt 2 2044))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:real-part:ulp3",
        "8.98846567431158E307",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 18]",
        "(import (rnrs)) (let ((scale (expt 2 2044))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:real-part:ulp3",
        "8.98846567431158E307",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 19]",
        "(import (rnrs)) (let ((scale (expt 2 2046))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:real-part:ulp3",
        "Infinity",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 20]",
        "(import (rnrs)) (let ((scale (expt 2 2046))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:real-part:ulp3",
        "Infinity",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 21]",
        "(import (rnrs)) (let ((scale (expt 2 2200))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:real-part:ulp3",
        "Infinity",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/1 [输入 22]",
        "(import (rnrs)) (let ((scale (expt 2 2200))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:real-part:ulp3",
        "Infinity",
    );
}
#[test]
fn java_0398_exactcomplexrangetest_rootsacrossbinaryboundariespreservequadrantsandoutputrange_2() {
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 1]",
        "(import (rnrs)) (let ((scale (expt 2 -2200))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:imag-part:ulp3",
        "-0.0",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 2]",
        "(import (rnrs)) (let ((scale (expt 2 -2200))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:imag-part:ulp3",
        "0.0",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 3]",
        "(import (rnrs)) (let ((scale (expt 2 -2148))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:imag-part:ulp3",
        "-4.9E-324",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 4]",
        "(import (rnrs)) (let ((scale (expt 2 -2148))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:imag-part:ulp3",
        "4.9E-324",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 5]",
        "(import (rnrs)) (let ((scale (expt 2 -2046))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:imag-part:ulp3",
        "-1.1125369292536007E-308",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 6]",
        "(import (rnrs)) (let ((scale (expt 2 -2046))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:imag-part:ulp3",
        "1.1125369292536007E-308",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 7]",
        "(import (rnrs)) (let ((scale (expt 2 -1024))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:imag-part:ulp3",
        "-7.458340731200207E-155",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 8]",
        "(import (rnrs)) (let ((scale (expt 2 -1024))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:imag-part:ulp3",
        "7.458340731200207E-155",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 9]",
        "(import (rnrs)) (let ((scale (expt 2 -2))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:imag-part:ulp3",
        "-0.5",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 10]",
        "(import (rnrs)) (let ((scale (expt 2 -2))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:imag-part:ulp3",
        "0.5",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 11]",
        "(import (rnrs)) (let ((scale (expt 2 0))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:imag-part:ulp3",
        "-1.0",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 12]",
        "(import (rnrs)) (let ((scale (expt 2 0))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:imag-part:ulp3",
        "1.0",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 13]",
        "(import (rnrs)) (let ((scale (expt 2 2))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:imag-part:ulp3",
        "-2.0",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 14]",
        "(import (rnrs)) (let ((scale (expt 2 2))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:imag-part:ulp3",
        "2.0",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 15]",
        "(import (rnrs)) (let ((scale (expt 2 1024))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:imag-part:ulp3",
        "-1.3407807929942597E154",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 16]",
        "(import (rnrs)) (let ((scale (expt 2 1024))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:imag-part:ulp3",
        "1.3407807929942597E154",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 17]",
        "(import (rnrs)) (let ((scale (expt 2 2044))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:imag-part:ulp3",
        "-4.49423283715579E307",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 18]",
        "(import (rnrs)) (let ((scale (expt 2 2044))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:imag-part:ulp3",
        "4.49423283715579E307",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 19]",
        "(import (rnrs)) (let ((scale (expt 2 2046))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:imag-part:ulp3",
        "-8.98846567431158E307",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 20]",
        "(import (rnrs)) (let ((scale (expt 2 2046))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:imag-part:ulp3",
        "8.98846567431158E307",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 21]",
        "(import (rnrs)) (let ((scale (expt 2 2200))) (sqrt (make-rectangular (* 3 scale) (* -4 scale))))",
        "float:imag-part:ulp3",
        "-Infinity",
    );
    check(
        "ExactComplexRangeTest#rootsAcrossBinaryBoundariesPreserveQuadrantsAndOutputRange/2 [输入 22]",
        "(import (rnrs)) (let ((scale (expt 2 2200))) (sqrt (make-rectangular (* 3 scale) (* 4 scale))))",
        "float:imag-part:ulp3",
        "Infinity",
    );
}
#[test]
fn java_0399_exactcomplexrangetest_smallerrootcomponentisrecoveredfromoriginalexactinput_1() {
    check(
        "ExactComplexRangeTest#smallerRootComponentIsRecoveredFromOriginalExactInput/1 [输入 1]",
        "(import (rnrs)) (sqrt (make-rectangular (* -1 (expt 10 400)) -1))",
        "float:real-part:ulp3",
        "5.0E-201",
    );
    check(
        "ExactComplexRangeTest#smallerRootComponentIsRecoveredFromOriginalExactInput/1 [输入 2]",
        "(import (rnrs)) (sqrt (make-rectangular (* -1 (expt 10 400)) 1))",
        "float:real-part:ulp3",
        "5.0E-201",
    );
    check(
        "ExactComplexRangeTest#smallerRootComponentIsRecoveredFromOriginalExactInput/1 [输入 3]",
        "(import (rnrs)) (sqrt (make-rectangular (* 1 (expt 10 400)) -1))",
        "float:real-part:ulp3",
        "1.0E200",
    );
    check(
        "ExactComplexRangeTest#smallerRootComponentIsRecoveredFromOriginalExactInput/1 [输入 4]",
        "(import (rnrs)) (sqrt (make-rectangular (* 1 (expt 10 400)) 1))",
        "float:real-part:ulp3",
        "1.0E200",
    );
}
#[test]
fn java_0400_exactcomplexrangetest_smallerrootcomponentisrecoveredfromoriginalexactinput_2() {
    check(
        "ExactComplexRangeTest#smallerRootComponentIsRecoveredFromOriginalExactInput/2 [输入 1]",
        "(import (rnrs)) (sqrt (make-rectangular (* -1 (expt 10 400)) -1))",
        "float:imag-part:ulp3",
        "-1.0E200",
    );
    check(
        "ExactComplexRangeTest#smallerRootComponentIsRecoveredFromOriginalExactInput/2 [输入 2]",
        "(import (rnrs)) (sqrt (make-rectangular (* -1 (expt 10 400)) 1))",
        "float:imag-part:ulp3",
        "1.0E200",
    );
    check(
        "ExactComplexRangeTest#smallerRootComponentIsRecoveredFromOriginalExactInput/2 [输入 3]",
        "(import (rnrs)) (sqrt (make-rectangular (* 1 (expt 10 400)) -1))",
        "float:imag-part:ulp3",
        "-5.0E-201",
    );
    check(
        "ExactComplexRangeTest#smallerRootComponentIsRecoveredFromOriginalExactInput/2 [输入 4]",
        "(import (rnrs)) (sqrt (make-rectangular (* 1 (expt 10 400)) 1))",
        "float:imag-part:ulp3",
        "5.0E-201",
    );
}
#[test]
fn java_0401_exactcomplexrangetest_onerootcomponentmayoverflowwithoutdestroyingtheother_1() {
    check(
        "ExactComplexRangeTest#oneRootComponentMayOverflowWithoutDestroyingTheOther/1",
        "(import (rnrs)) (sqrt (make-rectangular (expt 10 1000) (expt 10 400)))",
        "float:real-part:ulp3",
        "Infinity",
    );
}
#[test]
fn java_0402_exactcomplexrangetest_onerootcomponentmayoverflowwithoutdestroyingtheother_2() {
    check(
        "ExactComplexRangeTest#oneRootComponentMayOverflowWithoutDestroyingTheOther/2",
        "(import (rnrs)) (sqrt (make-rectangular (expt 10 1000) (expt 10 400)))",
        "float:imag-part:ulp3",
        "5.0E-101",
    );
}
#[test]
fn java_0403_exactcomplexrangetest_onerootcomponentmayoverflowwithoutdestroyingtheother_3() {
    check(
        "ExactComplexRangeTest#oneRootComponentMayOverflowWithoutDestroyingTheOther/3",
        "(import (rnrs)) (sqrt (make-rectangular (- (expt 10 1000)) (- (expt 10 400))))",
        "float:real-part:ulp3",
        "5.0E-101",
    );
}
#[test]
fn java_0404_exactcomplexrangetest_onerootcomponentmayoverflowwithoutdestroyingtheother_4() {
    check(
        "ExactComplexRangeTest#oneRootComponentMayOverflowWithoutDestroyingTheOther/4",
        "(import (rnrs)) (sqrt (make-rectangular (- (expt 10 1000)) (- (expt 10 400))))",
        "float:imag-part:ulp3",
        "-Infinity",
    );
}
#[test]
fn java_0405_exactcomplexrangetest_logarithmsusetheexactnormandprincipalargument_1() {
    check(
        "ExactComplexRangeTest#logarithmsUseTheExactNormAndPrincipalArgument/1 [输入 1]",
        "(import (rnrs)) (let ((scale (expt 10 -400))) (log (make-rectangular scale (- scale))))",
        "float:real-part:ulp3",
        "-920.6874636073384",
    );
    check(
        "ExactComplexRangeTest#logarithmsUseTheExactNormAndPrincipalArgument/1 [输入 2]",
        "(import (rnrs)) (let ((scale (expt 10 400))) (log (make-rectangular scale (- scale))))",
        "float:real-part:ulp3",
        "921.3806107878983",
    );
}
#[test]
fn java_0406_exactcomplexrangetest_logarithmsusetheexactnormandprincipalargument_2() {
    check(
        "ExactComplexRangeTest#logarithmsUseTheExactNormAndPrincipalArgument/2 [输入 1]",
        "(import (rnrs)) (let ((scale (expt 10 -400))) (log (make-rectangular scale (- scale))))",
        "float:imag-part:ulp3",
        "-0.7853981633974483",
    );
    check(
        "ExactComplexRangeTest#logarithmsUseTheExactNormAndPrincipalArgument/2 [输入 2]",
        "(import (rnrs)) (let ((scale (expt 10 400))) (log (make-rectangular scale (- scale))))",
        "float:imag-part:ulp3",
        "-0.7853981633974483",
    );
}
#[test]
fn java_0407_exactcomplexrangetest_logarithmsusetheexactnormandprincipalargument_3() {
    check(
        "ExactComplexRangeTest#logarithmsUseTheExactNormAndPrincipalArgument/3",
        "(import (rnrs)) (log 3/5+4/5i)",
        "float:real-part:ulp3",
        "0.0",
    );
}
#[test]
fn java_0408_exactcomplexrangetest_logarithmsusetheexactnormandprincipalargument_4() {
    check(
        "ExactComplexRangeTest#logarithmsUseTheExactNormAndPrincipalArgument/4",
        "(import (rnrs)) (let ((scale (expt 10 100))) (log (make-rectangular (/ (+ scale 1) scale) (/ 1 scale))))",
        "float:real-part:ulp3",
        "1.0E-100",
    );
}
#[test]
fn java_0409_exactcomplexrangetest_logarithmsusetheexactnormandprincipalargument_5() {
    check(
        "ExactComplexRangeTest#logarithmsUseTheExactNormAndPrincipalArgument/5",
        "(import (rnrs)) (let ((scale (expt 10 100))) (log (make-rectangular (/ (+ scale 1) scale) (/ 1 scale))))",
        "float:imag-part:ulp3",
        "1.0E-100",
    );
}
#[test]
fn java_0410_exactcomplexrangetest_exactangleandtwoargumentatanretainallquadrants_1() {
    check(
        "ExactComplexRangeTest#exactAngleAndTwoArgumentAtanRetainAllQuadrants/1 [输入 1]",
        "(import (rnrs)) (let ((scale (expt 10 -400))) (angle (make-rectangular (* -2 scale) (* -1 scale))))",
        "float:write:ulp3",
        "-2.677945044588987",
    );
    check(
        "ExactComplexRangeTest#exactAngleAndTwoArgumentAtanRetainAllQuadrants/1 [输入 2]",
        "(import (rnrs)) (let ((scale (expt 10 -400))) (angle (make-rectangular (* -2 scale) (* 1 scale))))",
        "float:write:ulp3",
        "2.677945044588987",
    );
    check(
        "ExactComplexRangeTest#exactAngleAndTwoArgumentAtanRetainAllQuadrants/1 [输入 3]",
        "(import (rnrs)) (let ((scale (expt 10 -400))) (angle (make-rectangular (* 2 scale) (* -1 scale))))",
        "float:write:ulp3",
        "-0.4636476090008061",
    );
    check(
        "ExactComplexRangeTest#exactAngleAndTwoArgumentAtanRetainAllQuadrants/1 [输入 4]",
        "(import (rnrs)) (let ((scale (expt 10 -400))) (angle (make-rectangular (* 2 scale) (* 1 scale))))",
        "float:write:ulp3",
        "0.4636476090008061",
    );
    check(
        "ExactComplexRangeTest#exactAngleAndTwoArgumentAtanRetainAllQuadrants/1 [输入 5]",
        "(import (rnrs)) (let ((scale (expt 10 400))) (angle (make-rectangular (* -2 scale) (* -1 scale))))",
        "float:write:ulp3",
        "-2.677945044588987",
    );
    check(
        "ExactComplexRangeTest#exactAngleAndTwoArgumentAtanRetainAllQuadrants/1 [输入 6]",
        "(import (rnrs)) (let ((scale (expt 10 400))) (angle (make-rectangular (* -2 scale) (* 1 scale))))",
        "float:write:ulp3",
        "2.677945044588987",
    );
    check(
        "ExactComplexRangeTest#exactAngleAndTwoArgumentAtanRetainAllQuadrants/1 [输入 7]",
        "(import (rnrs)) (let ((scale (expt 10 400))) (angle (make-rectangular (* 2 scale) (* -1 scale))))",
        "float:write:ulp3",
        "-0.4636476090008061",
    );
    check(
        "ExactComplexRangeTest#exactAngleAndTwoArgumentAtanRetainAllQuadrants/1 [输入 8]",
        "(import (rnrs)) (let ((scale (expt 10 400))) (angle (make-rectangular (* 2 scale) (* 1 scale))))",
        "float:write:ulp3",
        "0.4636476090008061",
    );
}
#[test]
fn java_0411_exactcomplexrangetest_exactangleandtwoargumentatanretainallquadrants_2() {
    check(
        "ExactComplexRangeTest#exactAngleAndTwoArgumentAtanRetainAllQuadrants/2 [输入 1]",
        "(import (rnrs)) (let ((scale (expt 10 -400))) (atan (* -1 scale) (* -2 scale)))",
        "float:write:ulp3",
        "-2.677945044588987",
    );
    check(
        "ExactComplexRangeTest#exactAngleAndTwoArgumentAtanRetainAllQuadrants/2 [输入 2]",
        "(import (rnrs)) (let ((scale (expt 10 -400))) (atan (* 1 scale) (* -2 scale)))",
        "float:write:ulp3",
        "2.677945044588987",
    );
    check(
        "ExactComplexRangeTest#exactAngleAndTwoArgumentAtanRetainAllQuadrants/2 [输入 3]",
        "(import (rnrs)) (let ((scale (expt 10 -400))) (atan (* -1 scale) (* 2 scale)))",
        "float:write:ulp3",
        "-0.4636476090008061",
    );
    check(
        "ExactComplexRangeTest#exactAngleAndTwoArgumentAtanRetainAllQuadrants/2 [输入 4]",
        "(import (rnrs)) (let ((scale (expt 10 -400))) (atan (* 1 scale) (* 2 scale)))",
        "float:write:ulp3",
        "0.4636476090008061",
    );
    check(
        "ExactComplexRangeTest#exactAngleAndTwoArgumentAtanRetainAllQuadrants/2 [输入 5]",
        "(import (rnrs)) (let ((scale (expt 10 400))) (atan (* -1 scale) (* -2 scale)))",
        "float:write:ulp3",
        "-2.677945044588987",
    );
    check(
        "ExactComplexRangeTest#exactAngleAndTwoArgumentAtanRetainAllQuadrants/2 [输入 6]",
        "(import (rnrs)) (let ((scale (expt 10 400))) (atan (* 1 scale) (* -2 scale)))",
        "float:write:ulp3",
        "2.677945044588987",
    );
    check(
        "ExactComplexRangeTest#exactAngleAndTwoArgumentAtanRetainAllQuadrants/2 [输入 7]",
        "(import (rnrs)) (let ((scale (expt 10 400))) (atan (* -1 scale) (* 2 scale)))",
        "float:write:ulp3",
        "-0.4636476090008061",
    );
    check(
        "ExactComplexRangeTest#exactAngleAndTwoArgumentAtanRetainAllQuadrants/2 [输入 8]",
        "(import (rnrs)) (let ((scale (expt 10 400))) (atan (* 1 scale) (* 2 scale)))",
        "float:write:ulp3",
        "0.4636476090008061",
    );
}
#[test]
fn java_0412_exactcomplexrangetest_mixedexactandfiniteinexactatanargumentskeeprelativescale_1() {
    check(
        "ExactComplexRangeTest#mixedExactAndFiniteInexactAtanArgumentsKeepRelativeScale/1",
        "(import (rnrs)) (atan 1e308 (expt 10 400))",
        "float:write:ulp3",
        "1.0E-92",
    );
}
#[test]
fn java_0413_exactcomplexrangetest_mixedexactandfiniteinexactatanargumentskeeprelativescale_2() {
    check(
        "ExactComplexRangeTest#mixedExactAndFiniteInexactAtanArgumentsKeepRelativeScale/2",
        "(import (rnrs)) (atan (/ 1 (expt 10 400)) 1e-308)",
        "float:write:ulp3",
        "1.0E-92",
    );
}
#[test]
fn java_0414_exactcomplexrangetest_mixedexactandfiniteinexactatanargumentskeeprelativescale_3() {
    check(
        "ExactComplexRangeTest#mixedExactAndFiniteInexactAtanArgumentsKeepRelativeScale/3",
        "(import (rnrs)) (atan (expt 10 400) 1e308)",
        "float:write:ulp3",
        "1.5707963267948966",
    );
}
#[test]
fn java_0415_exactcomplexrangetest_trueinfinitiesdonotturnfiniteexactargumentsintoinfinities_1() {
    check(
        "ExactComplexRangeTest#trueInfinitiesDoNotTurnFiniteExactArgumentsIntoInfinities/1",
        "(import (rnrs)) (atan +inf.0 (expt 10 400))",
        "float:write:ulp3",
        "1.5707963267948966",
    );
}
#[test]
fn java_0416_exactcomplexrangetest_trueinfinitiesdonotturnfiniteexactargumentsintoinfinities_2() {
    check(
        "ExactComplexRangeTest#trueInfinitiesDoNotTurnFiniteExactArgumentsIntoInfinities/2",
        "(import (rnrs)) (atan (expt 10 400) +inf.0)",
        "float:write:ulp3",
        "0.0",
    );
}
#[test]
fn java_0417_exactcomplexrangetest_trueinfinitiesdonotturnfiniteexactargumentsintoinfinities_3() {
    check(
        "ExactComplexRangeTest#trueInfinitiesDoNotTurnFiniteExactArgumentsIntoInfinities/3",
        "(import (rnrs)) (atan (expt 10 400) -inf.0)",
        "float:write:ulp3",
        "3.141592653589793",
    );
}
#[test]
fn java_0418_exactcomplexrangetest_trueinfinitiesdonotturnfiniteexactargumentsintoinfinities_4() {
    check(
        "ExactComplexRangeTest#trueInfinitiesDoNotTurnFiniteExactArgumentsIntoInfinities/4",
        "(import (rnrs)) (atan -inf.0 (- (expt 10 400)))",
        "float:write:ulp3",
        "-1.5707963267948966",
    );
}
#[test]
fn java_0419_exactcomplexrangetest_inexactbranchcutsandsignedzerokeeptheiroriginaldirection_1() {
    check(
        "ExactComplexRangeTest#inexactBranchCutsAndSignedZeroKeepTheirOriginalDirection/1",
        "(import (rnrs)) (list (eqv? (imag-part (sqrt -4.0-0.0i)) -2.0) (eqv? (imag-part (sqrt -4.0+0.0i)) 2.0) (< (imag-part (log -1.0-0.0i)) -3.14) (> (imag-part (log -1.0+0.0i)) 3.14) (eqv? (atan -0.0 (expt 10 400)) -0.0) (< (atan -0.0 (- (expt 10 400))) -3.14) (nan? (atan +nan.0 (expt 10 400))))",
        "write",
        "(#t #t #t #t #t #t #t)",
    );
}
#[test]
fn java_0420_exactcomplexrangetest_intermediatenormmayexceedthepublicexactresultlimit_1() {
    check(
        "ExactComplexRangeTest#intermediateNormMayExceedThePublicExactResultLimit/1",
        "(import (rnrs)) (let ((scale (bitwise-arithmetic-shift 1 40000))) (= (magnitude (make-rectangular (* 3 scale) (* 4 scale))) (* 5 scale)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0421_exactcomplexrangetest_intermediatenormmayexceedthepublicexactresultlimit_2() {
    check(
        "ExactComplexRangeTest#intermediateNormMayExceedThePublicExactResultLimit/2",
        "(import (rnrs)) (let ((scale (bitwise-arithmetic-shift 1 60000))) (log (make-rectangular scale scale)))",
        "float:real-part:ulp3",
        "41589.177407186995",
    );
}
#[test]
fn java_0422_exactcomplexrangetest_invalidargumentsandthepublicexactmagnitudelimitremainchecked_1()
{
    check(
        "ExactComplexRangeTest#invalidArgumentsAndThePublicExactMagnitudeLimitRemainChecked/1",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (atan 1+i 2))",
        "write",
        "#t",
    );
}
#[test]
fn java_0423_exactcomplexrangetest_invalidargumentsandthepublicexactmagnitudelimitremainchecked_2()
{
    check(
        "ExactComplexRangeTest#invalidArgumentsAndThePublicExactMagnitudeLimitRemainChecked/2",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (angle 'bad))",
        "write",
        "#t",
    );
}
#[test]
fn java_0424_exactcomplexrangetest_invalidargumentsandthepublicexactmagnitudelimitremainchecked_3()
{
    check(
        "ExactComplexRangeTest#invalidArgumentsAndThePublicExactMagnitudeLimitRemainChecked/3",
        "(import (rnrs)) (let ((scale (- (bitwise-arithmetic-shift 1 65534) 1))) (magnitude (make-rectangular (* 3 scale) (* 4 scale))))",
        "error",
        "restriction",
    );
}
#[test]
fn java_0425_exactcomplexrangetest_invalidargumentsandthepublicexactmagnitudelimitremainchecked_4()
{
    check(
        "ExactComplexRangeTest#invalidArgumentsAndThePublicExactMagnitudeLimitRemainChecked/4",
        "(import (rnrs)) (let ((scale (- (bitwise-arithmetic-shift 1 65534) 1))) (magnitude (make-rectangular (* 3 scale) (* 4 scale))))",
        "error_any",
        "",
    );
}
#[test]
fn java_0426_exactexponentiationtest_hugeandtinypositivebasessupportgeneralfractionalexponents_1() {
    check(
        "ExactExponentiationTest#hugeAndTinyPositiveBasesSupportGeneralFractionalExponents/1 [输入 1]",
        "(import (rnrs)) (expt (* 2 (expt 10 -400)) 0.5)",
        "float:write:relative",
        "1.414213562373095E-200",
    );
    check(
        "ExactExponentiationTest#hugeAndTinyPositiveBasesSupportGeneralFractionalExponents/1 [输入 2]",
        "(import (rnrs)) (expt (* 2 (expt 10 400)) 0.5)",
        "float:write:relative",
        "1.414213562373095E200",
    );
}
#[test]
fn java_0427_exactexponentiationtest_hugeandtinypositivebasessupportgeneralfractionalexponents_2() {
    check(
        "ExactExponentiationTest#hugeAndTinyPositiveBasesSupportGeneralFractionalExponents/2 [输入 1]",
        "(import (rnrs)) (expt (expt 10 -800) -1/4)",
        "float:write:relative",
        "1.0E200",
    );
    check(
        "ExactExponentiationTest#hugeAndTinyPositiveBasesSupportGeneralFractionalExponents/2 [输入 2]",
        "(import (rnrs)) (expt (expt 10 800) 1/4)",
        "float:write:relative",
        "1.0E200",
    );
}
#[test]
fn java_0428_exactexponentiationtest_hugeandtinypositivebasessupportgeneralfractionalexponents_3() {
    check(
        "ExactExponentiationTest#hugeAndTinyPositiveBasesSupportGeneralFractionalExponents/3 [输入 1]",
        "(import (rnrs)) (expt (expt 10 -800) 1/4)",
        "float:write:relative",
        "1.0E-200",
    );
    check(
        "ExactExponentiationTest#hugeAndTinyPositiveBasesSupportGeneralFractionalExponents/3 [输入 2]",
        "(import (rnrs)) (expt (expt 10 800) -1/4)",
        "float:write:relative",
        "1.0E-200",
    );
}
#[test]
fn java_0429_exactexponentiationtest_binaryboundarypowersdonotlosetheinputrange_1() {
    check(
        "ExactExponentiationTest#binaryBoundaryPowersDoNotLoseTheInputRange/1 [输入 1]",
        "(import (rnrs)) (expt (expt 2 -4000) 1/4)",
        "float:write:relative",
        "9.332636185032189E-302",
    );
    check(
        "ExactExponentiationTest#binaryBoundaryPowersDoNotLoseTheInputRange/1 [输入 2]",
        "(import (rnrs)) (expt (expt 2 -2200) 1/4)",
        "float:write:relative",
        "2.7133285516175262E-166",
    );
    check(
        "ExactExponentiationTest#binaryBoundaryPowersDoNotLoseTheInputRange/1 [输入 3]",
        "(import (rnrs)) (expt (expt 2 -2048) 1/4)",
        "float:write:relative",
        "7.458340731200207E-155",
    );
    check(
        "ExactExponentiationTest#binaryBoundaryPowersDoNotLoseTheInputRange/1 [输入 4]",
        "(import (rnrs)) (expt (expt 2 -1100) 1/4)",
        "float:write:relative",
        "1.6472184286297693E-83",
    );
    check(
        "ExactExponentiationTest#binaryBoundaryPowersDoNotLoseTheInputRange/1 [输入 5]",
        "(import (rnrs)) (expt (expt 2 1100) 1/4)",
        "float:write:relative",
        "6.070840288205404E82",
    );
    check(
        "ExactExponentiationTest#binaryBoundaryPowersDoNotLoseTheInputRange/1 [输入 6]",
        "(import (rnrs)) (expt (expt 2 2048) 1/4)",
        "float:write:relative",
        "1.3407807929942597E154",
    );
    check(
        "ExactExponentiationTest#binaryBoundaryPowersDoNotLoseTheInputRange/1 [输入 7]",
        "(import (rnrs)) (expt (expt 2 2200) 1/4)",
        "float:write:relative",
        "3.6855101804897865E165",
    );
    check(
        "ExactExponentiationTest#binaryBoundaryPowersDoNotLoseTheInputRange/1 [输入 8]",
        "(import (rnrs)) (expt (expt 2 4000) 1/4)",
        "float:write:relative",
        "1.0715086071862673E301",
    );
}
#[test]
fn java_0430_exactexponentiationtest_negativeexactrealbasesuseprincipalaxesandfractionalangles_1() {
    check(
        "ExactExponentiationTest#negativeExactRealBasesUsePrincipalAxesAndFractionalAngles/1 [输入 1]",
        "(import (rnrs)) (expt (- (expt 10 -400)) 0.5)",
        "float:real-part:relative",
        "0",
    );
    check(
        "ExactExponentiationTest#negativeExactRealBasesUsePrincipalAxesAndFractionalAngles/1 [输入 2]",
        "(import (rnrs)) (expt (- (expt 10 400)) 0.5)",
        "float:real-part:relative",
        "0",
    );
}
#[test]
fn java_0431_exactexponentiationtest_negativeexactrealbasesuseprincipalaxesandfractionalangles_2() {
    check(
        "ExactExponentiationTest#negativeExactRealBasesUsePrincipalAxesAndFractionalAngles/2 [输入 1]",
        "(import (rnrs)) (expt (- (expt 10 -400)) 0.5)",
        "float:imag-part:relative",
        "1.0E-200",
    );
    check(
        "ExactExponentiationTest#negativeExactRealBasesUsePrincipalAxesAndFractionalAngles/2 [输入 2]",
        "(import (rnrs)) (expt (- (expt 10 400)) 0.5)",
        "float:imag-part:relative",
        "1.0E200",
    );
}
#[test]
fn java_0432_exactexponentiationtest_negativeexactrealbasesuseprincipalaxesandfractionalangles_3() {
    check(
        "ExactExponentiationTest#negativeExactRealBasesUsePrincipalAxesAndFractionalAngles/3 [输入 1]",
        "(import (rnrs)) (expt (- (expt 10 -400)) 1/4)",
        "components:relative",
        "7.071067811865476E-101,7.071067811865475E-101",
    );
    check(
        "ExactExponentiationTest#negativeExactRealBasesUsePrincipalAxesAndFractionalAngles/3 [输入 2]",
        "(import (rnrs)) (expt (- (expt 10 400)) 1/4)",
        "components:relative",
        "7.071067811865476E99,7.071067811865475E99",
    );
}
#[test]
fn java_0433_exactexponentiationtest_negativeexactrealbasesuseprincipalaxesandfractionalangles_4() {
    check(
        "ExactExponentiationTest#negativeExactRealBasesUsePrincipalAxesAndFractionalAngles/4",
        "(import (rnrs)) (list (expt -2 3.0) (expt -2 4.0) (expt -2 -2.0))",
        "write",
        "(-8.0 16.0 0.25)",
    );
}
#[test]
fn java_0434_exactexponentiationtest_negativeexactrealbasesuseprincipalaxesandfractionalangles_5() {
    check(
        "ExactExponentiationTest#negativeExactRealBasesUsePrincipalAxesAndFractionalAngles/5",
        "(import (rnrs)) (expt (- (expt 10 400)) 2.0)",
        "float:write:relative",
        "Infinity",
    );
}
#[test]
fn java_0435_exactexponentiationtest_exactcomplexbaseskeeptheirquadrantsandmagnitude_1() {
    check(
        "ExactExponentiationTest#exactComplexBasesKeepTheirQuadrantsAndMagnitude/1 [输入 1]",
        "(import (rnrs)) (let ((n (expt 10 -400))) (expt (make-rectangular (* -1 n) (* -1 n)) 1/4))",
        "components:relative",
        "9.067240416921095E-101,-6.058536351465153E-101",
    );
    check(
        "ExactExponentiationTest#exactComplexBasesKeepTheirQuadrantsAndMagnitude/1 [输入 2]",
        "(import (rnrs)) (let ((n (expt 10 -400))) (expt (make-rectangular (* -1 n) (* 1 n)) 1/4))",
        "components:relative",
        "9.067240416921095E-101,6.058536351465153E-101",
    );
    check(
        "ExactExponentiationTest#exactComplexBasesKeepTheirQuadrantsAndMagnitude/1 [输入 3]",
        "(import (rnrs)) (let ((n (expt 10 -400))) (expt (make-rectangular (* 1 n) (* -1 n)) 1/4))",
        "components:relative",
        "1.0695539323639859E-100,-2.1274750472674303E-101",
    );
    check(
        "ExactExponentiationTest#exactComplexBasesKeepTheirQuadrantsAndMagnitude/1 [输入 4]",
        "(import (rnrs)) (let ((n (expt 10 -400))) (expt (make-rectangular (* 1 n) (* 1 n)) 1/4))",
        "components:relative",
        "1.0695539323639859E-100,2.1274750472674303E-101",
    );
    check(
        "ExactExponentiationTest#exactComplexBasesKeepTheirQuadrantsAndMagnitude/1 [输入 5]",
        "(import (rnrs)) (let ((n (expt 10 400))) (expt (make-rectangular (* -1 n) (* -1 n)) 1/4))",
        "components:relative",
        "9.067240416921096E99,-6.058536351465153E99",
    );
    check(
        "ExactExponentiationTest#exactComplexBasesKeepTheirQuadrantsAndMagnitude/1 [输入 6]",
        "(import (rnrs)) (let ((n (expt 10 400))) (expt (make-rectangular (* -1 n) (* 1 n)) 1/4))",
        "components:relative",
        "9.067240416921096E99,6.058536351465153E99",
    );
    check(
        "ExactExponentiationTest#exactComplexBasesKeepTheirQuadrantsAndMagnitude/1 [输入 7]",
        "(import (rnrs)) (let ((n (expt 10 400))) (expt (make-rectangular (* 1 n) (* -1 n)) 1/4))",
        "components:relative",
        "1.0695539323639858E100,-2.1274750472674304E99",
    );
    check(
        "ExactExponentiationTest#exactComplexBasesKeepTheirQuadrantsAndMagnitude/1 [输入 8]",
        "(import (rnrs)) (let ((n (expt 10 400))) (expt (make-rectangular (* 1 n) (* 1 n)) 1/4))",
        "components:relative",
        "1.0695539323639858E100,2.1274750472674304E99",
    );
}
#[test]
fn java_0436_exactexponentiationtest_complexexponentsretainfiniteradiusandphase_1() {
    check(
        "ExactExponentiationTest#complexExponentsRetainFiniteRadiusAndPhase/1 [输入 1]",
        "(import (rnrs)) (expt (expt 10 -400) 0.5+0.001i)",
        "components:relative",
        "6.049971512390657E-201,-7.96227635160081E-201",
    );
    check(
        "ExactExponentiationTest#complexExponentsRetainFiniteRadiusAndPhase/1 [输入 2]",
        "(import (rnrs)) (expt (expt 10 400) 0.5+0.001i)",
        "components:relative",
        "6.049971512390657E199,7.96227635160081E199",
    );
}
#[test]
fn java_0437_exactexponentiationtest_complexexponentsretainfiniteradiusandphase_2() {
    check(
        "ExactExponentiationTest#complexExponentsRetainFiniteRadiusAndPhase/2 [输入 1]",
        "(import (rnrs)) (expt (expt 10 -400) +i)",
        "components:relative",
        "-0.8538859887580265,0.5204601024120173",
    );
    check(
        "ExactExponentiationTest#complexExponentsRetainFiniteRadiusAndPhase/2 [输入 2]",
        "(import (rnrs)) (expt (expt 10 400) +i)",
        "components:relative",
        "-0.8538859887580265,-0.5204601024120173",
    );
}
#[test]
fn java_0438_exactexponentiationtest_complexexponentsretainfiniteradiusandphase_3() {
    check(
        "ExactExponentiationTest#complexExponentsRetainFiniteRadiusAndPhase/3 [输入 1]",
        "(import (rnrs)) (expt (- (expt 10 -400)) 0.5+0.25i)",
        "components:relative",
        "-3.633644662615593E-201,-2.754012363973953E-201",
    );
    check(
        "ExactExponentiationTest#complexExponentsRetainFiniteRadiusAndPhase/3 [输入 2]",
        "(import (rnrs)) (expt (- (expt 10 400)) 0.5+0.25i)",
        "components:relative",
        "3.633644662615563E199,-2.7540123639739928E199",
    );
}
#[test]
fn java_0439_exactexponentiationtest_nearunityoffsetssurvivemultiplicationbyhugeexactrationals_1() {
    check(
        "ExactExponentiationTest#nearUnityOffsetsSurviveMultiplicationByHugeExactRationals/1 [输入 1]",
        "(import (rnrs)) (let ((n (expt 10 400))) (expt (/ (+ n -1) n) (/ n 3)))",
        "float:write:relative",
        "0.7165313105737893",
    );
    check(
        "ExactExponentiationTest#nearUnityOffsetsSurviveMultiplicationByHugeExactRationals/1 [输入 2]",
        "(import (rnrs)) (let ((n (expt 10 400))) (expt (/ (+ n 1) n) (/ n 3)))",
        "float:write:relative",
        "1.3956124250860895",
    );
}
#[test]
fn java_0440_exactexponentiationtest_nearunityoffsetssurvivemultiplicationbyhugeexactrationals_2() {
    check(
        "ExactExponentiationTest#nearUnityOffsetsSurviveMultiplicationByHugeExactRationals/2 [输入 1]",
        "(import (rnrs)) (let ((n (expt 10 400))) (expt (/ (+ n -1) n) (make-rectangular n 1)))",
        "float:real-part:relative",
        "0.36787944117144233",
    );
    check(
        "ExactExponentiationTest#nearUnityOffsetsSurviveMultiplicationByHugeExactRationals/2 [输入 2]",
        "(import (rnrs)) (let ((n (expt 10 400))) (expt (/ (+ n 1) n) (make-rectangular n 1)))",
        "float:real-part:relative",
        "2.7182818284590455",
    );
}
#[test]
fn java_0441_exactexponentiationtest_nearunityoffsetssurvivemultiplicationbyhugeexactrationals_3() {
    check(
        "ExactExponentiationTest#nearUnityOffsetsSurviveMultiplicationByHugeExactRationals/3",
        "(import (rnrs)) (expt 1 (/ (expt 10 400) 3))",
        "float:write:relative",
        "1",
    );
}
#[test]
fn java_0442_exactexponentiationtest_nearpositiveaxisargumentssurvivehugeexactmultipliers_1() {
    check(
        "ExactExponentiationTest#nearPositiveAxisArgumentsSurviveHugeExactMultipliers/1 [输入 1]",
        "(import (rnrs)) (let ((n (expt 10 400))) (expt (make-rectangular 1 (/ -1 n)) (/ n 3)))",
        "components:relative",
        "0.9449569463147377,-0.3271946967961522",
    );
    check(
        "ExactExponentiationTest#nearPositiveAxisArgumentsSurviveHugeExactMultipliers/1 [输入 2]",
        "(import (rnrs)) (let ((n (expt 10 400))) (expt (make-rectangular 1 (/ 1 n)) (/ n 3)))",
        "components:relative",
        "0.9449569463147377,0.3271946967961522",
    );
}
#[test]
fn java_0443_exactexponentiationtest_negativerealphasereducestheexactexponentbeforerounding_1() {
    check(
        "ExactExponentiationTest#negativeRealPhaseReducesTheExactExponentBeforeRounding/1",
        "(import (rnrs)) (expt -1 (/ (expt 10 400) 3))",
        "components:relative",
        "-0.5000000000000004,-0.8660254037844385",
    );
}
#[test]
fn java_0444_exactexponentiationtest_negativerealphasereducestheexactexponentbeforerounding_2() {
    check(
        "ExactExponentiationTest#negativeRealPhaseReducesTheExactExponentBeforeRounding/2",
        "(import (rnrs)) (expt (- (expt 10 400)) 3.0)",
        "float:write:relative",
        "-Infinity",
    );
}
#[test]
fn java_0445_exactexponentiationtest_exactintegerfastpathsandpublicbudgetsremainchecked_1() {
    check(
        "ExactExponentiationTest#exactIntegerFastPathsAndPublicBudgetsRemainChecked/1",
        "(import (rnrs)) (list (expt 5 3) (expt 5 -3) (expt 5 0) (expt 1+i 2))",
        "write",
        "(125 1/125 1 0+2i)",
    );
}
#[test]
fn java_0446_exactexponentiationtest_exactintegerfastpathsandpublicbudgetsremainchecked_2() {
    check(
        "ExactExponentiationTest#exactIntegerFastPathsAndPublicBudgetsRemainChecked/2",
        "(import (rnrs)) (expt 2 65537)",
        "error",
        "restriction",
    );
}
#[test]
fn java_0447_exactexponentiationtest_exactintegerfastpathsandpublicbudgetsremainchecked_3() {
    check(
        "ExactExponentiationTest#exactIntegerFastPathsAndPublicBudgetsRemainChecked/3",
        "(import (rnrs)) (expt 2 65537)",
        "error_any",
        "",
    );
}
#[test]
fn java_0448_exactexponentiationtest_exactintegerfastpathsandpublicbudgetsremainchecked_4() {
    check(
        "ExactExponentiationTest#exactIntegerFastPathsAndPublicBudgetsRemainChecked/4",
        "(import (rnrs)) (expt 1+i 65537)",
        "error",
        "restriction",
    );
}
#[test]
fn java_0449_exactexponentiationtest_exactintegerfastpathsandpublicbudgetsremainchecked_5() {
    check(
        "ExactExponentiationTest#exactIntegerFastPathsAndPublicBudgetsRemainChecked/5",
        "(import (rnrs)) (expt 1+i 65537)",
        "error_any",
        "",
    );
}
#[test]
fn java_0450_exactexponentiationtest_exactintegerfastpathsandpublicbudgetsremainchecked_6() {
    check(
        "ExactExponentiationTest#exactIntegerFastPathsAndPublicBudgetsRemainChecked/6",
        "(import (rnrs)) (expt 2 65536)",
        "error",
        "restriction",
    );
}
#[test]
fn java_0451_exactexponentiationtest_exactintegerfastpathsandpublicbudgetsremainchecked_7() {
    check(
        "ExactExponentiationTest#exactIntegerFastPathsAndPublicBudgetsRemainChecked/7",
        "(import (rnrs)) (expt 2 65536)",
        "error_any",
        "",
    );
}
#[test]
fn java_0452_exactexponentiationtest_exactintegerfastpathsandpublicbudgetsremainchecked_8() {
    check(
        "ExactExponentiationTest#exactIntegerFastPathsAndPublicBudgetsRemainChecked/8",
        "(import (rnrs)) (expt -1 (/ (expt 10 400) 2))",
        "error",
        "restriction",
    );
}
#[test]
fn java_0453_exactexponentiationtest_exactintegerfastpathsandpublicbudgetsremainchecked_9() {
    check(
        "ExactExponentiationTest#exactIntegerFastPathsAndPublicBudgetsRemainChecked/9",
        "(import (rnrs)) (expt -1 (/ (expt 10 400) 2))",
        "error_any",
        "",
    );
}
#[test]
fn java_0454_exactexponentiationtest_inexactbranchcutsandtruenonfiniteargumentskeeptheirpath_1() {
    check(
        "ExactExponentiationTest#inexactBranchCutsAndTrueNonfiniteArgumentsKeepTheirPath/1",
        "(import (rnrs)) (and (< (imag-part (expt -4.0-0.0i 0.5)) -1.99) (> (imag-part (expt -4.0+0.0i 0.5)) 1.99) (infinite? (expt +inf.0 0.5)) (nan? (expt 2 +nan.0)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0455_exactexponentiationtest_renamedimportsanddynamicevalusethesamerangepreservingpath_1() {
    check(
        "ExactExponentiationTest#renamedImportsAndDynamicEvalUseTheSameRangePreservingPath/1",
        "(import (rnrs) (rename (only (rnrs base) expt) (expt power))) (< (abs (- (/ (power (expt 10 800) 1/4) 1e200) 1)) 1e-12)",
        "write",
        "#t",
    );
}
#[test]
fn java_0456_exactexponentiationtest_renamedimportsanddynamicevalusethesamerangepreservingpath_2() {
    check(
        "ExactExponentiationTest#renamedImportsAndDynamicEvalUseTheSameRangePreservingPath/2",
        "(import (rnrs) (rnrs eval)) (< (abs (- (/ (eval '(expt (expt 10 -800) -1/4) (environment '(rnrs))) 1e200) 1)) 1e-12)",
        "write",
        "#t",
    );
}
#[test]
fn java_0457_exactexponentiationtest_invalidinputsretainsourceandenginereuse_1() {
    check(
        "ExactExponentiationTest#invalidInputsRetainSourceAndEngineReuse/1 [输入 1]",
        "(import (rnrs))\n(expt 'bad 1/4)",
        "error_any",
        "",
    );
    check(
        "ExactExponentiationTest#invalidInputsRetainSourceAndEngineReuse/1 [输入 2]",
        "(import (rnrs))\n(expt 2 'bad)",
        "error_any",
        "",
    );
}
#[test]
fn java_0458_exactexponentiationtest_invalidinputsretainsourceandenginereuse_2() {
    check(
        "ExactExponentiationTest#invalidInputsRetainSourceAndEngineReuse/2 [输入 1]",
        "(import (rnrs))\n(expt 'bad 1/4)",
        "error",
        "assertion",
    );
    check(
        "ExactExponentiationTest#invalidInputsRetainSourceAndEngineReuse/2 [输入 2]",
        "(import (rnrs))\n(expt 2 'bad)",
        "error",
        "assertion",
    );
}
#[test]
fn java_0459_exactexponentiationtest_invalidinputsretainsourceandenginereuse_5() {
    check(
        "ExactExponentiationTest#invalidInputsRetainSourceAndEngineReuse/5 [输入 1]",
        "(import (rnrs)) (+ 40 2)",
        "write",
        "42",
    );
    check(
        "ExactExponentiationTest#invalidInputsRetainSourceAndEngineReuse/5 [输入 2]",
        "(import (rnrs)) (+ 40 2)",
        "write",
        "42",
    );
}
#[test]
fn java_0460_exacttranscendentaltest_nonsquarerootsusetheresultrangeinsteadoftheinputrange_1() {
    check(
        "ExactTranscendentalTest#nonsquareRootsUseTheResultRangeInsteadOfTheInputRange/1",
        "(import (rnrs)) (sqrt (* 2 (expt 10 400)))",
        "float:write:ulp2",
        "1.414213562373095E200",
    );
}
#[test]
fn java_0461_exacttranscendentaltest_nonsquarerootsusetheresultrangeinsteadoftheinputrange_2() {
    check(
        "ExactTranscendentalTest#nonsquareRootsUseTheResultRangeInsteadOfTheInputRange/2",
        "(import (rnrs)) (sqrt (/ 2 (expt 10 400)))",
        "float:write:ulp2",
        "1.414213562373095E-200",
    );
}
#[test]
fn java_0462_exacttranscendentaltest_negativeexactrootskeeptheprincipalimaginarypart_4() {
    check(
        "ExactTranscendentalTest#negativeExactRootsKeepThePrincipalImaginaryPart/4 [输入 1]",
        "(import (rnrs)) (sqrt (* -2 (expt 10 400)))",
        "float:imag-part:ulp2",
        "1.414213562373095E200",
    );
    check(
        "ExactTranscendentalTest#negativeExactRootsKeepThePrincipalImaginaryPart/4 [输入 2]",
        "(import (rnrs)) (sqrt (/ -2 (expt 10 400)))",
        "float:imag-part:ulp2",
        "1.414213562373095E-200",
    );
}
#[test]
fn java_0463_exacttranscendentaltest_exactperfectsquaresremainexactateveryscale_1() {
    check(
        "ExactTranscendentalTest#exactPerfectSquaresRemainExactAtEveryScale/1",
        "(import (rnrs)) (let ((big (expt 10 1000))) (and (exact? (sqrt big)) (= (sqrt big) (expt 10 500)) (exact? (sqrt (/ 1 big))) (= (sqrt (/ 1 big)) (/ 1 (expt 10 500))) (exact? (sqrt (- big))) (= (imag-part (sqrt (- big))) (expt 10 500))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0464_exacttranscendentaltest_logarithmsofhugeandtinyexactnumbersstayfinite_1() {
    check(
        "ExactTranscendentalTest#logarithmsOfHugeAndTinyExactNumbersStayFinite/1",
        "(import (rnrs)) (log (expt 10 1000))",
        "float:write:ulp2",
        "2302.5850929940457",
    );
}
#[test]
fn java_0465_exacttranscendentaltest_logarithmsofhugeandtinyexactnumbersstayfinite_2() {
    check(
        "ExactTranscendentalTest#logarithmsOfHugeAndTinyExactNumbersStayFinite/2",
        "(import (rnrs)) (log (/ 1 (expt 10 1000)))",
        "float:write:ulp2",
        "-2302.5850929940457",
    );
}
#[test]
fn java_0466_exacttranscendentaltest_logarithmsofhugeandtinyexactnumbersstayfinite_3() {
    check(
        "ExactTranscendentalTest#logarithmsOfHugeAndTinyExactNumbersStayFinite/3",
        "(import (rnrs)) (let ((big (expt 10 1000))) (log big (* big big)))",
        "float:write:ulp2",
        "0.5",
    );
}
#[test]
fn java_0467_exacttranscendentaltest_exactdifferencesnearonearenotlostbeforetakingthelogarithm_1() {
    check(
        "ExactTranscendentalTest#exactDifferencesNearOneAreNotLostBeforeTakingTheLogarithm/1",
        "(import (rnrs)) (let ((scale (expt 10 100))) (log (/ (+ scale 1) scale)))",
        "float:write:ulp2",
        "1.0E-100",
    );
}
#[test]
fn java_0468_exacttranscendentaltest_exactdifferencesnearonearenotlostbeforetakingthelogarithm_2() {
    check(
        "ExactTranscendentalTest#exactDifferencesNearOneAreNotLostBeforeTakingTheLogarithm/2",
        "(import (rnrs)) (let ((scale (expt 10 100))) (log (/ (- scale 1) scale)))",
        "float:write:ulp2",
        "-1.0E-100",
    );
}
#[test]
fn java_0469_exacttranscendentaltest_exactdifferencesnearonearenotlostbeforetakingthelogarithm_3() {
    check(
        "ExactTranscendentalTest#exactDifferencesNearOneAreNotLostBeforeTakingTheLogarithm/3",
        "(import (rnrs)) (log 1/2)",
        "float:write:ulp2",
        "-0.6931471805599453",
    );
}
#[test]
fn java_0470_exacttranscendentaltest_exactdifferencesnearonearenotlostbeforetakingthelogarithm_4() {
    check(
        "ExactTranscendentalTest#exactDifferencesNearOneAreNotLostBeforeTakingTheLogarithm/4",
        "(import (rnrs)) (log 2)",
        "float:write:ulp2",
        "0.6931471805599453",
    );
}
#[test]
fn java_0471_exacttranscendentaltest_complexlogarithmbranchesandbasessharetheexactrealrange_1() {
    check(
        "ExactTranscendentalTest#complexLogarithmBranchesAndBasesShareTheExactRealRange/1",
        "(import (rnrs)) (log (- (expt 10 1000)))",
        "float:real-part:ulp2",
        "2302.5850929940457",
    );
}
#[test]
fn java_0472_exacttranscendentaltest_complexlogarithmbranchesandbasessharetheexactrealrange_2() {
    check(
        "ExactTranscendentalTest#complexLogarithmBranchesAndBasesShareTheExactRealRange/2",
        "(import (rnrs)) (log (- (expt 10 1000)))",
        "float:imag-part:ulp2",
        "3.141592653589793",
    );
}
#[test]
fn java_0473_exacttranscendentaltest_complexlogarithmbranchesandbasessharetheexactrealrange_3() {
    check(
        "ExactTranscendentalTest#complexLogarithmBranchesAndBasesShareTheExactRealRange/3",
        "(import (rnrs)) (let ((big (expt 10 1000))) (and (< (abs (- (real-part (log (- big) big)) 1.0)) 1e-14) (< (magnitude (- (log (- big) (- big)) 1.0)) 1e-14) (< (magnitude (- (log 1+i big) (/ (log 1+i) (* 1000 (log 10.0))))) 1e-14)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0474_exacttranscendentaltest_ordinaryinexactspecialvaluesandargumentchecksremainintact_1() {
    check(
        "ExactTranscendentalTest#ordinaryInexactSpecialValuesAndArgumentChecksRemainIntact/1",
        "(import (rnrs)) (list (eqv? (sqrt -0.0) -0.0) (infinite? (sqrt +inf.0)) (nan? (sqrt +nan.0)) (eqv? (log 0.0) -inf.0) (nan? (log +nan.0)) (guard (c ((assertion-violation? c) #t)) (log 'bad)))",
        "write",
        "(#t #t #t #t #t #t)",
    );
}
#[test]
fn java_0475_exceptiontest_continuablehandlerreturnsmultiplevaluesandisreinstalled_1() {
    check(
        "ExceptionTest#continuableHandlerReturnsMultipleValuesAndIsReinstalled/1",
        "(with-exception-handler (lambda (x) (+ x 1)) (lambda () (list (raise-continuable 1) (raise-continuable 2))))",
        "write",
        "(2 3)",
    );
}
#[test]
fn java_0476_exceptiontest_continuablehandlerreturnsmultiplevaluesandisreinstalled_2() {
    check(
        "ExceptionTest#continuableHandlerReturnsMultipleValuesAndIsReinstalled/2",
        "(with-exception-handler (lambda (x) (values 1 2)) (lambda () (raise-continuable 'x)))",
        "value_count",
        "2",
    );
}
#[test]
fn java_0477_exceptiontest_noncontinuablehandlercannotreturnnormally_1() {
    check(
        "ExceptionTest#nonContinuableHandlerCannotReturnNormally/1",
        "(call/cc (lambda (escape) (with-exception-handler (lambda (c) (escape (non-continuable-violation? c))) (lambda () (with-exception-handler (lambda (x) 1) (lambda () (raise 'x)))))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0478_exceptiontest_returningfromwithhandlerrestorestheouterhandler_1() {
    check(
        "ExceptionTest#returningFromWithHandlerRestoresTheOuterHandler/1",
        "(with-exception-handler (lambda (c) 'outer) (lambda () (with-exception-handler (lambda (c) 'inner) (lambda () 1)) (raise-continuable 'x)))",
        "write",
        "outer",
    );
}
#[test]
fn java_0479_exceptiontest_compositeconditionaccessorsfindfirstmatchingcomponent_1() {
    check(
        "ExceptionTest#compositeConditionAccessorsFindFirstMatchingComponent/1",
        "(define c (condition (make-error) (make-message-condition \"first\") (make-message-condition \"second\") (make-irritants-condition '(3)))) (list (error? c) (serious-condition? c) (condition-message c) (condition-irritants c))",
        "write",
        "(#t #t \"first\" (3))",
    );
}
#[test]
fn java_0480_exceptiontest_compositeconditionaccessorsfindfirstmatchingcomponent_2() {
    check(
        "ExceptionTest#compositeConditionAccessorsFindFirstMatchingComponent/2",
        "(error? 'something)",
        "write",
        "#f",
    );
}
#[test]
fn java_0481_exceptiontest_compositeconditionaccessorsfindfirstmatchingcomponent_3() {
    check(
        "ExceptionTest#compositeConditionAccessorsFindFirstMatchingComponent/3",
        "(simple-conditions (condition))",
        "write",
        "()",
    );
}
#[test]
fn java_0482_exceptiontest_guardsupportsdispatchreceiversanduncaughtpropagation_1() {
    check(
        "ExceptionTest#guardSupportsDispatchReceiversAndUncaughtPropagation/1",
        "(guard (c ((pair? c) => (lambda (p) 4)) (else 2)) (raise '(x)))",
        "write",
        "4",
    );
}
#[test]
fn java_0483_exceptiontest_guardsupportsdispatchreceiversanduncaughtpropagation_2() {
    check(
        "ExceptionTest#guardSupportsDispatchReceiversAndUncaughtPropagation/2",
        "(guard (outer (else outer)) (guard (inner ((number? inner) 0)) (raise 9)))",
        "write",
        "0",
    );
}
#[test]
fn java_0484_exceptiontest_guardsupportsdispatchreceiversanduncaughtpropagation_3() {
    check(
        "ExceptionTest#guardSupportsDispatchReceiversAndUncaughtPropagation/3",
        "(guard (outer (else outer)) (guard (inner ((pair? inner) 0)) (raise 9)))",
        "write",
        "9",
    );
}
#[test]
fn java_0485_exceptiontest_guardsupportsdispatchreceiversanduncaughtpropagation_4() {
    check(
        "ExceptionTest#guardSupportsDispatchReceiversAndUncaughtPropagation/4",
        "(guard (c (else (list (error? c) (condition-message c) (condition-who c) (condition-irritants c)))) (error 'test \"bad\" 1 2))",
        "write",
        "(#t \"bad\" test (1 2))",
    );
}
#[test]
fn java_0486_exceptiontest_guardnormalreturnpreservesmultiplevaluesandinternaldefinitions_1() {
    check(
        "ExceptionTest#guardNormalReturnPreservesMultipleValuesAndInternalDefinitions/1",
        "(guard (c (else 0)) (define x 1) (values x 2))",
        "value_count",
        "2",
    );
}
#[test]
fn java_0487_exceptiontest_guardnormalreturnpreservesmultiplevaluesandinternaldefinitions_2() {
    check(
        "ExceptionTest#guardNormalReturnPreservesMultipleValuesAndInternalDefinitions/2",
        "(guard (c ((assertion-violation? c) #t)) (car 1))",
        "write",
        "#t",
    );
}
#[test]
fn java_0488_exceptiontest_guardnormalreturnpreservesmultiplevaluesandinternaldefinitions_3() {
    check(
        "ExceptionTest#guardNormalReturnPreservesMultipleValuesAndInternalDefinitions/3",
        "(guard (c ((assertion-violation? c) #t)) (assert #f))",
        "write",
        "#t",
    );
}
#[test]
fn java_0489_exceptiontest_unhandledguardresumesoriginaldynamicenvironmentbeforereraising_1() {
    check(
        "ExceptionTest#unhandledGuardResumesOriginalDynamicEnvironmentBeforeReraising/1",
        "(define log '()) (define (push x) (set! log (cons x log))) (define answer (guard (c (else 'caught)) (guard (c ((pair? c) 1)) (dynamic-wind (lambda () (push 'before)) (lambda () (raise 'x)) (lambda () (push 'after)))))) (list answer (reverse log))",
        "write",
        "(caught (before after before after))",
    );
}
#[test]
fn java_0490_exceptiontest_handlerfailureusesprevioushandlerandwindcleanup_1() {
    check(
        "ExceptionTest#handlerFailureUsesPreviousHandlerAndWindCleanup/1",
        "(define log '()) (define answer (call/cc (lambda (escape) (with-exception-handler (lambda (c) (escape 'type-error)) (lambda () (dynamic-wind (lambda () #f) (lambda () (with-exception-handler (lambda (c) (car 1)) (lambda () (raise 'x)))) (lambda () (set! log (cons 'after log))))))))) (list answer log)",
        "write",
        "(type-error (after))",
    );
}
#[test]
fn java_0491_exceptiontest_embeddingretainstheunhandledschemeobject_1() {
    check(
        "ExceptionTest#embeddingRetainsTheUnhandledSchemeObject/1",
        "(raise '(message 42))",
        "error_any",
        "",
    );
}
#[test]
fn java_0492_exceptiontest_embeddingretainstheunhandledschemeobject_2() {
    check(
        "ExceptionTest#embeddingRetainsTheUnhandledSchemeObject/2",
        "(raise '(message 42))",
        "error",
        "uncaught",
    );
}
#[test]
fn java_0493_exceptiontest_uninitializedlocationsandrepeatedinitializerreturnsareassertionviolations_1()
 {
    check(
        "ExceptionTest#uninitializedLocationsAndRepeatedInitializerReturnsAreAssertionViolations/1",
        "(guard (c ((assertion-violation? c) #t)) (letrec ((x x)) x))",
        "write",
        "#t",
    );
}
#[test]
fn java_0494_exceptiontest_uninitializedlocationsandrepeatedinitializerreturnsareassertionviolations_2()
 {
    check(
        "ExceptionTest#uninitializedLocationsAndRepeatedInitializerReturnsAreAssertionViolations/2",
        "(guard (c ((assertion-violation? c) #t)) (let ((saved #f)) (letrec ((x (call/cc (lambda (k) (set! saved k) 1)))) (saved 2))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0495_exceptiontest_simpleconditionsusethestandardrecordhierarchy_1() {
    check(
        "ExceptionTest#simpleConditionsUseTheStandardRecordHierarchy/1",
        "(import (rnrs)) (define c (make-message-condition \"text\")) (list (record? c) (eq? (record-rtd c) (record-type-descriptor &message)) ((record-predicate (record-type-descriptor &condition)) c) (record? (condition c (make-error))) (eq? (car (simple-conditions c)) c))",
        "write",
        "(#t #t #t #f #t)",
    );
}
#[test]
fn java_0496_exceptiontest_simpleconditionsusethestandardrecordhierarchy_2() {
    check(
        "ExceptionTest#simpleConditionsUseTheStandardRecordHierarchy/2",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (condition-predicate (make-record-type-descriptor 'bad #f #f #f #f '#())))",
        "write",
        "#t",
    );
}
#[test]
fn java_0497_exceptiontest_customconditionsinheritfieldsandinspectthefirstmatchingcomponent_1() {
    check(
        "ExceptionTest#customConditionsInheritFieldsAndInspectTheFirstMatchingComponent/1",
        "(import (rnrs)) (define-condition-type &base &condition make-base base? (x base-x)) (define-condition-type &child &base make-child child? (y child-y)) (define c (condition (make-message-condition \"message\") (make-child 1 2) (make-base 8))) (list (base? c) (child? c) (base-x c) (child-y c) (base-x (make-base 8)) ((record-accessor (record-type-descriptor &base) 0) (car (cdr (simple-conditions c)))))",
        "write",
        "(#t #t 1 2 8 1)",
    );
}
#[test]
fn java_0498_exceptiontest_customconditionsinheritfieldsandinspectthefirstmatchingcomponent_2() {
    check(
        "ExceptionTest#customConditionsInheritFieldsAndInspectTheFirstMatchingComponent/2",
        "(import (rnrs)) (define-condition-type &custom &error make-custom custom?) (guard (c ((custom? c) (error? c))) (raise (make-custom)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0499_exceptiontest_conditionaccessorsrunarbitrarycallbacksthroughthevm_1() {
    check(
        "ExceptionTest#conditionAccessorsRunArbitraryCallbacksThroughTheVm/1",
        "(import (rnrs)) (define get (condition-accessor (record-type-descriptor &message) (lambda (c) (values 1 2)))) (call-with-values (lambda () (get (condition (make-error) (make-message-condition \"x\")))) list)",
        "write",
        "(1 2)",
    );
}
#[test]
fn java_0500_exceptiontest_conditionaccessorsrunarbitrarycallbacksthroughthevm_2() {
    check(
        "ExceptionTest#conditionAccessorsRunArbitraryCallbacksThroughTheVm/2",
        "(import (rnrs)) (call/cc (lambda (escape) ((condition-accessor (record-type-descriptor &message) (lambda (c) (escape 'escaped))) (make-message-condition \"x\"))))",
        "write",
        "escaped",
    );
}
#[test]
fn java_0501_exceptiontest_conditionaccessorsrunarbitrarycallbacksthroughthevm_3() {
    check(
        "ExceptionTest#conditionAccessorsRunArbitraryCallbacksThroughTheVm/3",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) ((condition-accessor (record-type-descriptor &message) values) (make-error)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0502_exceptiontest_customconditiontypescanbeexportedasrecordnames_1() {
    check(
        "ExceptionTest#customConditionTypesCanBeExportedAsRecordNames/1",
        "(library (errors) (export &broken make-broken broken? broken-code) (import (rnrs conditions)) (define-condition-type &broken &error make-broken broken? (code broken-code))) (import (rnrs) (errors)) (define c (condition (make-broken 42) (make-message-condition \"bad\"))) (list (broken? c) (broken-code c) (eq? (record-type-parent (record-type-descriptor &broken)) (record-type-descriptor &error)))",
        "write",
        "(#t 42 #t)",
    );
}
#[test]
fn java_0503_exceptiontest_ioconditionsretaininheritedfieldsandstandardaccessornames_1() {
    check(
        "ExceptionTest#ioConditionsRetainInheritedFieldsAndStandardAccessorNames/1",
        "(import (rnrs)) (define c (condition (make-i/o-invalid-position-error 12) (make-i/o-file-is-read-only-error 'file) (make-i/o-encoding-error 'port 65))) (list (i/o-error? c) (i/o-filename-error? c) (i/o-error-position c) (i/o-error-filename c) (i/o-error-port c) (i/o-encoding-error-char c))",
        "write",
        "(#t #t 12 file port 65)",
    );
}
#[test]
fn java_0504_expansionbindingrestrictiontest_deferredvariableinitializersmayusenewbindings_1() {
    check(
        "ExpansionBindingRestrictionTest#deferredVariableInitializersMayUseNewBindings/1",
        "(import (rnrs)) (let ((x 5)) (define lambda list) (lambda x x))",
        "write",
        "(5 5)",
    );
}
#[test]
fn java_0505_expansionbindingrestrictiontest_deferredvariableinitializersmayusenewbindings_2() {
    check(
        "ExpansionBindingRestrictionTest#deferredVariableInitializersMayUseNewBindings/2",
        "(import (rnrs)) (let () (define (get) (later)) (define-syntax later (syntax-rules () ((_) 42))) (get))",
        "write",
        "42",
    );
}
#[test]
fn java_0506_expansionbindingrestrictiontest_shadowingbeforemacrouseislegal_1() {
    check(
        "ExpansionBindingRestrictionTest#shadowingBeforeMacroUseIsLegal/1",
        "(import (rnrs)) (let-syntax ((def0 (syntax-rules () ((_ x) (define x 0))))) (let ((z 3)) (define def0 list) (def0 z) (list z)))",
        "write",
        "(3)",
    );
}
#[test]
fn java_0507_expansionbindingrestrictiontest_transformerlocalshadowdoesnotprotecttheoutername_1() {
    check(
        "ExpansionBindingRestrictionTest#transformerLocalShadowDoesNotProtectTheOuterName/1",
        "(import (rnrs)) (let () (define-syntax foo (lambda (e) (let ((+ -)) (+ 1 2)))) (define + 2) (foo))",
        "write",
        "-1",
    );
}
#[test]
fn java_0508_expansionbindingrestrictiontest_templateskeepreferencesdeferreduntiltheiruse_1() {
    check(
        "ExpansionBindingRestrictionTest#templatesKeepReferencesDeferredUntilTheirUse/1 [输入 1]",
        "(import (rnrs)) (let () (define-syntax m (syntax-rules () ((_) (later)))) (define (later) 42) (m))",
        "write",
        "42",
    );
    check(
        "ExpansionBindingRestrictionTest#templatesKeepReferencesDeferredUntilTheirUse/1 [输入 2]",
        "(import (rnrs)) (let () (define-syntax m (lambda (e) (syntax (later)))) (define (later) 42) (m))",
        "write",
        "42",
    );
    check(
        "ExpansionBindingRestrictionTest#templatesKeepReferencesDeferredUntilTheirUse/1 [输入 3]",
        "(import (rnrs)) (let () (define-syntax m (identifier-syntax (later))) (define (later) 42) m)",
        "write",
        "42",
    );
}
#[test]
fn java_0509_expansionbindingrestrictiontest_hygienicintroductionsdonotcollidebyspelling_1() {
    check(
        "ExpansionBindingRestrictionTest#hygienicIntroductionsDoNotCollideBySpelling/1",
        "(import (rnrs)) (let-syntax ((def (syntax-rules () ((_ name) (begin (define hidden 1) (define name 42)))))) (let () (def x) (define hidden 2) x))",
        "write",
        "42",
    );
}
#[test]
fn java_0510_expansionbindingrestrictiontest_hygienicintroductionsdonotcollidebyspelling_2() {
    check(
        "ExpansionBindingRestrictionTest#hygienicIntroductionsDoNotCollideBySpelling/2",
        "(import (rnrs)) (let-syntax ((def (syntax-rules () ((_ name) (define name 0))))) (let () (def x) (define-syntax local (syntax-rules () ((_ def) (let () (define def 42) def)))) (list x (local def))))",
        "write",
        "(0 42)",
    );
}
#[test]
fn java_0511_expansionbindingrestrictiontest_freeidentifiercomparisonusesthenearestvariableorkeywordbinding_1()
 {
    check(
        "ExpansionBindingRestrictionTest#freeIdentifierComparisonUsesTheNearestVariableOrKeywordBinding/1",
        "(import (rnrs)) (let-syntax ((same? (lambda (stx) (syntax-case stx () ((_ id) (if (free-identifier=? #'id #'lambda) #'#t #'#f)))))) (list (same? lambda) (let () (define-syntax lambda (syntax-rules () ((_ x) x))) (same? lambda))))",
        "write",
        "(#t #f)",
    );
}
#[test]
fn java_0512_expansionbindingrestrictiontest_freeidentifiercomparisonusesthenearestvariableorkeywordbinding_2()
 {
    check(
        "ExpansionBindingRestrictionTest#freeIdentifierComparisonUsesTheNearestVariableOrKeywordBinding/2",
        "(import (rnrs)) (let ((x 1)) (let-syntax ((same? (lambda (stx) (syntax-case stx () ((_ id) (if (free-identifier=? #'id #'x) #'#t #'#f)))))) (let () (define-syntax x (syntax-rules () ((_) 42))) (same? x))))",
        "write",
        "#f",
    );
}
#[test]
fn java_0513_expansionbindingrestrictiontest_rejectedcompilationdoesnotpollutelaterevaluations_1() {
    check(
        "ExpansionBindingRestrictionTest#rejectedCompilationDoesNotPolluteLaterEvaluations/1",
        "(import (rnrs)) (let () (define define 17) (list define))",
        "error_any",
        "",
    );
}
#[test]
fn java_0514_expansionbindingrestrictiontest_rejectedcompilationdoesnotpollutelaterevaluations_2() {
    check(
        "ExpansionBindingRestrictionTest#rejectedCompilationDoesNotPolluteLaterEvaluations/2",
        "(import (rnrs)) (+ 40 2)",
        "write",
        "42",
    );
}
#[test]
fn java_0515_expansionreentrytest_nestedevalcanvisitanewlibraryandapplyitsproceduralmacro_1() {
    check(
        "ExpansionReentryTest#nestedEvalCanVisitANewLibraryAndApplyItsProceduralMacro/1",
        "(library (helper) (export inner) (import (rnrs)) (define-syntax inner (lambda (stx) #'42))) (import (rnrs) (for (rnrs eval) expand)) (define-syntax outer (let ((e (environment '(rnrs) '(helper)))) (lambda (stx) (datum->syntax #'outer (eval '(inner) e))))) (list (outer) (outer))",
        "write",
        "(42 42)",
    );
}
#[test]
fn java_0516_expansionreentrytest_nestedactivationssharethesamelibrarycellswithoutlosingtheouterlexicalframe_1()
 {
    check(
        "ExpansionReentryTest#nestedActivationsShareTheSameLibraryCellsWithoutLosingTheOuterLexicalFrame/1",
        "(library (shared) (export next) (import (rnrs)) (define n 0) (define (next) (set! n (+ n 1)) n)) (library (inner) (export inner) (import (rnrs) (for (shared) expand)) (define-syntax inner (lambda (stx) (datum->syntax #'inner (next))))) (import (rnrs) (for (rnrs eval) expand) (for (shared) expand)) (define-syntax outer (lambda (stx) (let* ((a (next)) (b (eval '(inner) (environment '(rnrs) '(inner)))) (c (next))) (datum->syntax #'outer (list 'quote (list a b c)))))) (list (outer) (outer))",
        "write",
        "((1 2 3) (4 5 6))",
    );
}
#[test]
fn java_0517_expansionreentrytest_nestedmacrocanescapetoanactiveouterexpansioncontinuation_1() {
    check(
        "ExpansionReentryTest#nestedMacroCanEscapeToAnActiveOuterExpansionContinuation/1",
        "(library (shared) (export box) (import (rnrs)) (define box (vector #f))) (library (inner) (export inner) (import (rnrs) (for (shared) expand)) (define-syntax inner (lambda (stx) ((vector-ref box 0) #'42)))) (import (rnrs) (for (rnrs eval) expand) (for (shared) expand)) (define-syntax outer (lambda (stx) (call/cc (lambda (leave) (vector-set! box 0 leave) (eval '(inner) (environment '(rnrs) '(inner))) #'0)))) (outer)",
        "write",
        "42",
    );
}
#[test]
fn java_0518_expansionreentrytest_crossactivationescaperunsinnerandouterdynamicwindafterproceduresonce_1()
 {
    check(
        "ExpansionReentryTest#crossActivationEscapeRunsInnerAndOuterDynamicWindAfterProceduresOnce/1",
        "(library (shared) (export box add events) (import (rnrs)) (define box (vector #f)) (define entries '()) (define (add e) (set! entries (append entries (list e)))) (define (events) entries)) (library (inner) (export inner) (import (rnrs) (for (shared) expand)) (define-syntax inner (lambda (stx) (dynamic-wind (lambda () (add 'inner-in)) (lambda () ((vector-ref box 0) #'42)) (lambda () (add 'inner-out)))))) (import (rnrs) (for (rnrs eval) expand) (for (shared) expand)) (define-syntax outer (lambda (stx) (let ((value (call/cc (lambda (leave) (vector-set! box 0 leave) (dynamic-wind (lambda () (add 'outer-in)) (lambda () (eval '(inner) (environment '(rnrs) '(inner)))) (lambda () (add 'outer-out))))))) (datum->syntax #'outer (list 'quote (list (syntax->datum value) (events))))))) (outer)",
        "write",
        "(42 (outer-in inner-in inner-out outer-out))",
    );
}
#[test]
fn java_0519_expansionreentrytest_outerhandlerscatchnestedmacrosyntaxconditionsandtherealmremainsusable_1()
 {
    check(
        "ExpansionReentryTest#outerHandlersCatchNestedMacroSyntaxConditionsAndTheRealmRemainsUsable/1",
        "(library (inner) (export bad good) (import (rnrs)) (define-syntax bad (lambda (stx) (syntax-violation 'bad \"nested\" stx))) (define-syntax good (lambda (stx) #'42))) (import (rnrs) (for (rnrs eval) expand)) (define-syntax outer (lambda (stx) (let ((e (environment '(rnrs) '(inner)))) (let ((caught (guard (c ((syntax-violation? c) (condition-message c))) (eval '(bad) e)))) (datum->syntax #'outer (list 'quote (list caught (eval '(good) e)))))))) (outer)",
        "write",
        "(\"nested\" 42)",
    );
}
#[test]
fn java_0520_expansionreentrytest_completedlibraryinitializationcontinuationcannotreturnasecondtime_1()
 {
    check(
        "ExpansionReentryTest#completedLibraryInitializationContinuationCannotReturnASecondTime/1",
        "(library (init) (export resume) (import (rnrs)) (define saved #f) (define (resume) (saved 7)) (call/cc (lambda (k) (set! saved k) 1))) (import (rnrs) (init)) (resume)",
        "error_any",
        "",
    );
}
#[test]
fn java_0521_expansionreentrytest_completedlibraryinitializationcontinuationcannotreturnasecondtime_2()
 {
    check(
        "ExpansionReentryTest#completedLibraryInitializationContinuationCannotReturnASecondTime/2",
        "(library (init) (export resume) (import (rnrs)) (define saved #f) (define (resume) (saved 7)) (call/cc (lambda (k) (set! saved k) 1))) (import (rnrs) (init)) (resume)",
        "error",
        "assertion",
    );
}
#[test]
fn java_0522_expansionreentrytest_failuresduringnestedlibraryvisitsdonotinvalidateothercompletedlibraries_1()
 {
    check(
        "ExpansionReentryTest#failuresDuringNestedLibraryVisitsDoNotInvalidateOtherCompletedLibraries/1",
        "(library (bad) (export missing) (import (rnrs)) (define-syntax m (lambda (stx) #'1)))\n(library (good) (export m) (import (rnrs)) (define-syntax m (lambda (stx) #'42)))\n(import (rnrs) (for (rnrs eval) expand)) (define-syntax outer (lambda (stx) (guard (c (else #f)) (environment '(bad))) (datum->syntax #'outer (eval '(m) (environment '(rnrs) '(good)))))) (outer)",
        "write",
        "42",
    );
}
#[test]
fn java_0523_expansionreentrytest_expansionescapeunwindsmultiplesuspendedcompileractivations_1() {
    check(
        "ExpansionReentryTest#expansionEscapeUnwindsMultipleSuspendedCompilerActivations/1",
        "(library (shared) (export box) (import (rnrs)) (define box (vector #f))) (library (last) (export last) (import (rnrs) (for (shared) expand)) (define-syntax last (lambda (stx) ((vector-ref box 0) #'42)))) (library (middle) (export middle) (import (rnrs) (for (rnrs eval) expand)) (define-syntax middle (lambda (stx) (eval '(last) (environment '(rnrs) '(last))) #'0))) (import (rnrs) (for (rnrs eval) expand) (for (shared) expand)) (define-syntax outer (lambda (stx) (call/cc (lambda (leave) (vector-set! box 0 leave) (eval '(middle) (environment '(rnrs) '(middle))) #'0)))) (outer)",
        "write",
        "42",
    );
}
#[test]
fn java_0524_expansionreentrytest_recursivedynamicexpansionhasaboundeddepthinsteadofoverflowingthejavastack_1()
 {
    check(
        "ExpansionReentryTest#recursiveDynamicExpansionHasABoundedDepthInsteadOfOverflowingTheJavaStack/1",
        "(library (recursive) (export again) (import (rnrs) (for (rnrs eval) expand)) (define-syntax again (lambda (stx) (eval '(again) (environment '(rnrs) '(recursive))) #'0)))\n(import (recursive)) (again)",
        "error_any",
        "",
    );
}
#[test]
fn java_0525_expansionreentrytest_recursivedynamicexpansionhasaboundeddepthinsteadofoverflowingthejavastack_2()
 {
    check(
        "ExpansionReentryTest#recursiveDynamicExpansionHasABoundedDepthInsteadOfOverflowingTheJavaStack/2",
        "(library (recursive) (export again) (import (rnrs) (for (rnrs eval) expand)) (define-syntax again (lambda (stx) (eval '(again) (environment '(rnrs) '(recursive))) #'0)))\n(import (recursive)) (again)",
        "error",
        "restriction",
    );
}
#[test]
fn java_0526_expansionreentrytest_recursivedynamicexpansionhasaboundeddepthinsteadofoverflowingthejavastack_4()
 {
    check(
        "ExpansionReentryTest#recursiveDynamicExpansionHasABoundedDepthInsteadOfOverflowingTheJavaStack/4",
        "(library (recursive) (export again) (import (rnrs) (for (rnrs eval) expand)) (define-syntax again (lambda (stx) (eval '(again) (environment '(rnrs) '(recursive))) #'0)))\n(+ 40 2)",
        "write",
        "42",
    );
}
#[test]
fn java_0527_expansionsourcetest_syntaxandcompilefailuresincludethecurrentlyfailingtransformer_2() {
    check(
        "ExpansionSourceTest#syntaxAndCompileFailuresIncludeTheCurrentlyFailingTransformer/2",
        "(import (rnrs)) (define-syntax only (syntax-rules () ((_ x) x))) (only)",
        "error",
        "syntax",
    );
}
#[test]
fn java_0528_expansionsourcetest_syntaxandcompilefailuresincludethecurrentlyfailingtransformer_8() {
    check(
        "ExpansionSourceTest#syntaxAndCompileFailuresIncludeTheCurrentlyFailingTransformer/8",
        "(import (rnrs)) (define-syntax bad (syntax-rules () ((_) missing))) (bad)",
        "error",
        "compile",
    );
}
#[test]
fn java_0529_expansionsourcetest_identifierreferencesandvariableassignmentsarenamedbytheirsyntaxbinding_9()
 {
    check(
        "ExpansionSourceTest#identifierReferencesAndVariableAssignmentsAreNamedByTheirSyntaxBinding/9",
        "(import (rnrs)) (define-syntax ref (identifier-syntax 1)) (set! ref 2)",
        "error",
        "compile",
    );
}
#[test]
fn java_0530_expansionsourcetest_importedmacrosidentifytheusesiteandtheoriginallibraryrevision_1() {
    check(
        "ExpansionSourceTest#importedMacrosIdentifyTheUseSiteAndTheOriginalLibraryRevision/1",
        "(library (origin) (export fail) (import (rnrs)) (define-syntax fail (syntax-rules () ((_) (car 1)))))\n(import (rnrs) (origin)) (fail)",
        "error_any",
        "",
    );
}
#[test]
fn java_0531_expansionsourcetest_longexpansionhistoriesremainiterableandrespectdiagnosticlimits_2()
{
    check(
        "ExpansionSourceTest#longExpansionHistoriesRemainIterableAndRespectDiagnosticLimits/2",
        "(import (rnrs)) (define-syntax again (syntax-rules () ((_) (again)))) (again)",
        "error",
        "restriction",
    );
}
#[test]
fn java_0532_externalr6rsregressiontest_arithmeticfoldspreservesignedzerowithoutaddinganidentityoperand_1()
 {
    check(
        "ExternalR6rsRegressionTest#arithmeticFoldsPreserveSignedZeroWithoutAddingAnIdentityOperand/1",
        "(import (rnrs)) (and (eqv? (+ -0.0 -0.0) -0.0) (eqv? (+ -0.0) -0.0) (eqv? (+ 0.0 -0.0) 0.0) (eqv? (+ -0.0 0.0) 0.0) (eqv? (* -0.0) -0.0) (eqv? (* -0.0 1.0) -0.0) (= (+) 0) (= (*) 1))",
        "write",
        "#t",
    );
}
#[test]
fn java_0533_externalr6rsregressiontest_unarynegationflipsbothcomplexcoordinatesincludingzero_1() {
    check(
        "ExternalR6rsRegressionTest#unaryNegationFlipsBothComplexCoordinatesIncludingZero/1",
        "(import (rnrs)) (and (eqv? (- 0.0) -0.0) (eqv? (- -0.0) 0.0) (eqv? (- 0.0-0.0i) -0.0+0.0i) (eqv? (- -0.0+0.0i) 0.0-0.0i) (eqv? (- 2/3) -2/3) (= (- 2+i) -2-i))",
        "write",
        "#t",
    );
}
#[test]
fn java_0534_externalr6rsregressiontest_foldentrypointscontinuetorejectnonnumbers_1() {
    check(
        "ExternalR6rsRegressionTest#foldEntryPointsContinueToRejectNonNumbers/1 [输入 1]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (+ #f) #f)",
        "write",
        "#t",
    );
    check(
        "ExternalR6rsRegressionTest#foldEntryPointsContinueToRejectNonNumbers/1 [输入 2]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (* #f) #f)",
        "write",
        "#t",
    );
    check(
        "ExternalR6rsRegressionTest#foldEntryPointsContinueToRejectNonNumbers/1 [输入 3]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (- #f) #f)",
        "write",
        "#t",
    );
    check(
        "ExternalR6rsRegressionTest#foldEntryPointsContinueToRejectNonNumbers/1 [输入 4]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (/ #f) #f)",
        "write",
        "#t",
    );
    check(
        "ExternalR6rsRegressionTest#foldEntryPointsContinueToRejectNonNumbers/1 [输入 5]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (+ 1 #f) #f)",
        "write",
        "#t",
    );
    check(
        "ExternalR6rsRegressionTest#foldEntryPointsContinueToRejectNonNumbers/1 [输入 6]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (- 1 #f) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0535_externalr6rsregressiontest_unquoteinsertszeroormanysinglevaluesintolistsandvectors_1()
{
    check(
        "ExternalR6rsRegressionTest#unquoteInsertsZeroOrManySingleValuesIntoListsAndVectors/1",
        "(import (rnrs)) `(a (unquote 'b 'c) (unquote) d)",
        "write",
        "(a b c d)",
    );
}
#[test]
fn java_0536_externalr6rsregressiontest_unquoteinsertszeroormanysinglevaluesintolistsandvectors_2()
{
    check(
        "ExternalR6rsRegressionTest#unquoteInsertsZeroOrManySingleValuesIntoListsAndVectors/2",
        "(import (rnrs)) `#(a (unquote 'b 'c) (unquote) d)",
        "write",
        "#(a b c d)",
    );
}
#[test]
fn java_0537_externalr6rsregressiontest_unquoteinsertszeroormanysinglevaluesintolistsandvectors_3()
{
    check(
        "ExternalR6rsRegressionTest#unquoteInsertsZeroOrManySingleValuesIntoListsAndVectors/3",
        "(import (rnrs)) `((unquote 1 2) . ,3)",
        "write",
        "(1 2 . 3)",
    );
}
#[test]
fn java_0538_externalr6rsregressiontest_unquoteinsertszeroormanysinglevaluesintolistsandvectors_4()
{
    check(
        "ExternalR6rsRegressionTest#unquoteInsertsZeroOrManySingleValuesIntoListsAndVectors/4",
        "(import (rnrs)) `((unquote))",
        "write",
        "()",
    );
}
#[test]
fn java_0539_externalr6rsregressiontest_splicinginsertszeroormanyproperlists_1() {
    check(
        "ExternalR6rsRegressionTest#splicingInsertsZeroOrManyProperLists/1",
        "(import (rnrs)) `(a (unquote-splicing '(b) '(c)) (unquote-splicing) d)",
        "write",
        "(a b c d)",
    );
}
#[test]
fn java_0540_externalr6rsregressiontest_splicinginsertszeroormanyproperlists_2() {
    check(
        "ExternalR6rsRegressionTest#splicingInsertsZeroOrManyProperLists/2",
        "(import (rnrs)) `#(a (unquote-splicing '(b) '(c)) (unquote-splicing) d)",
        "write",
        "#(a b c d)",
    );
}
#[test]
fn java_0541_externalr6rsregressiontest_splicinginsertszeroormanyproperlists_3() {
    check(
        "ExternalR6rsRegressionTest#splicingInsertsZeroOrManyProperLists/3",
        "(import (rnrs)) `((unquote-splicing '(1) '(2)) . ,3)",
        "write",
        "(1 2 . 3)",
    );
}
#[test]
fn java_0542_externalr6rsregressiontest_splicinginsertszeroormanyproperlists_4() {
    check(
        "ExternalR6rsRegressionTest#splicingInsertsZeroOrManyProperLists/4",
        "(import (rnrs)) `((unquote-splicing))",
        "write",
        "()",
    );
}
#[test]
fn java_0543_externalr6rsregressiontest_nestedmarkersretainoperandsandallowinnersplicing_1() {
    check(
        "ExternalR6rsRegressionTest#nestedMarkersRetainOperandsAndAllowInnerSplicing/1",
        "(import (rnrs)) (let ((q '((append x y) (sqrt 9)))) ``(foo ,,@q))",
        "write",
        "(quasiquote (foo (unquote (append x y) (sqrt 9))))",
    );
}
#[test]
fn java_0544_externalr6rsregressiontest_nestedmarkersretainoperandsandallowinnersplicing_2() {
    check(
        "ExternalR6rsRegressionTest#nestedMarkersRetainOperandsAndAllowInnerSplicing/2",
        "(import (rnrs)) ``((unquote ,1 ,2) (unquote-splicing ,'(3) ,'(4)))",
        "write",
        "(quasiquote ((unquote 1 2) (unquote-splicing (3) (4))))",
    );
}
#[test]
fn java_0545_externalr6rsregressiontest_nestedmarkersretainoperandsandallowinnersplicing_3() {
    check(
        "ExternalR6rsRegressionTest#nestedMarkersRetainOperandsAndAllowInnerSplicing/3",
        "(import (rnrs)) (let ((q '(a b))) ``,,@q)",
        "write",
        "(quasiquote (unquote a b))",
    );
}
#[test]
fn java_0546_externalr6rsregressiontest_renamedmarkersusebindingidentityateverydepth_1() {
    check(
        "ExternalR6rsRegressionTest#renamedMarkersUseBindingIdentityAtEveryDepth/1",
        "(import (prefix (rnrs base) s:)) (s:quasiquote ((s:unquote 1 2) (s:unquote-splicing)))",
        "write",
        "(1 2)",
    );
}
#[test]
fn java_0547_externalr6rsregressiontest_renamedmarkersusebindingidentityateverydepth_2() {
    check(
        "ExternalR6rsRegressionTest#renamedMarkersUseBindingIdentityAtEveryDepth/2",
        "(import (prefix (rnrs base) s:)) (s:quasiquote (s:quasiquote ((s:unquote 1 2))))",
        "write",
        "(s:quasiquote ((s:unquote 1 2)))",
    );
}
#[test]
fn java_0548_externalr6rsregressiontest_renamedmarkersusebindingidentityateverydepth_3() {
    check(
        "ExternalR6rsRegressionTest#renamedMarkersUseBindingIdentityAtEveryDepth/3",
        "(import (rnrs)) (let ((unquote #f)) `((unquote 1 2)))",
        "write",
        "((unquote 1 2))",
    );
}
#[test]
fn java_0549_externalr6rsregressiontest_insertedexpressionsretainsinglevaluechecksandexceptions_1()
{
    check(
        "ExternalR6rsRegressionTest#insertedExpressionsRetainSingleValueChecksAndExceptions/1",
        "(import (rnrs)) `((unquote (values 1 2)))",
        "error",
        "values",
    );
}
#[test]
fn java_0550_externalr6rsregressiontest_insertedexpressionsretainsinglevaluechecksandexceptions_2()
{
    check(
        "ExternalR6rsRegressionTest#insertedExpressionsRetainSingleValueChecksAndExceptions/2",
        "(import (rnrs)) `((unquote (values 1 2)))",
        "error_any",
        "",
    );
}
#[test]
fn java_0551_externalr6rsregressiontest_insertedexpressionsretainsinglevaluechecksandexceptions_3()
{
    check(
        "ExternalR6rsRegressionTest#insertedExpressionsRetainSingleValueChecksAndExceptions/3",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) `((unquote-splicing '(1) 2)) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0552_externalr6rsregressiontest_insertedexpressionsretainsinglevaluechecksandexceptions_4()
{
    check(
        "ExternalR6rsRegressionTest#insertedExpressionsRetainSingleValueChecksAndExceptions/4",
        "(import (rnrs)) (guard (c (else c)) `((unquote 1 (raise 'caught))))",
        "write",
        "caught",
    );
}
#[test]
fn java_0553_externalr6rsregressiontest_enormousrightshiftsreturnsignextensionwithoutallocation_1()
{
    check(
        "ExternalR6rsRegressionTest#enormousRightShiftsReturnSignExtensionWithoutAllocation/1",
        "(import (rnrs)) (let ((n (expt 2 1000))) (list (bitwise-arithmetic-shift-right 42 n) (bitwise-arithmetic-shift-right -42 n) (bitwise-arithmetic-shift 42 (- n)) (bitwise-arithmetic-shift -42 (- n)) (bitwise-arithmetic-shift-left 0 n)))",
        "write",
        "(0 -1 0 -1 0)",
    );
}
#[test]
fn java_0554_externalr6rsregressiontest_enormousrightshiftsreturnsignextensionwithoutallocation_2()
{
    check(
        "ExternalR6rsRegressionTest#enormousRightShiftsReturnSignExtensionWithoutAllocation/2",
        "(import (rnrs)) (list (bitwise-arithmetic-shift-right 7 3) (bitwise-arithmetic-shift-right -8 3) (bitwise-arithmetic-shift-right 8 3) (bitwise-arithmetic-shift-right -9 3))",
        "write",
        "(0 -1 1 -2)",
    );
}
#[test]
fn java_0555_externalr6rsregressiontest_shiftingstillcheckstypesdirectionsandleftshiftbudget_1() {
    check(
        "ExternalR6rsRegressionTest#shiftingStillChecksTypesDirectionsAndLeftShiftBudget/1 [输入 1]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (bitwise-arithmetic-shift-right 1 -1) #f)",
        "write",
        "#t",
    );
    check(
        "ExternalR6rsRegressionTest#shiftingStillChecksTypesDirectionsAndLeftShiftBudget/1 [输入 2]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (bitwise-arithmetic-shift-left 0 (- (expt 2 1000))) #f)",
        "write",
        "#t",
    );
    check(
        "ExternalR6rsRegressionTest#shiftingStillChecksTypesDirectionsAndLeftShiftBudget/1 [输入 3]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (bitwise-arithmetic-shift-right #f (expt 2 1000)) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0556_externalr6rsregressiontest_shiftingstillcheckstypesdirectionsandleftshiftbudget_2() {
    check(
        "ExternalR6rsRegressionTest#shiftingStillChecksTypesDirectionsAndLeftShiftBudget/2",
        "(import (rnrs)) (bitwise-arithmetic-shift-left 1 65537)",
        "error",
        "restriction",
    );
}
#[test]
fn java_0557_externalr6rsregressiontest_shiftingstillcheckstypesdirectionsandleftshiftbudget_3() {
    check(
        "ExternalR6rsRegressionTest#shiftingStillChecksTypesDirectionsAndLeftShiftBudget/3",
        "(import (rnrs)) (bitwise-arithmetic-shift-left 1 65537)",
        "error_any",
        "",
    );
}
#[test]
fn java_0558_externalr6rsregressiontest_explicitdefaultparentdescriptorsupportscustomchildprotocol_1()
 {
    check(
        "ExternalR6rsRegressionTest#explicitDefaultParentDescriptorSupportsCustomChildProtocol/1",
        "(import (rnrs)) (let* ((p (make-record-type-descriptor 'p #f #f #f #f '#((immutable x)))) (c (make-record-type-descriptor 'c p #f #f #f '#((immutable y)))) (pd (make-record-constructor-descriptor p #f #f)) (cd (make-record-constructor-descriptor c pd (lambda (k) (lambda (x y) ((k x) y))))) (value ((record-constructor cd) 1 2))) (list ((record-accessor p 0) value) ((record-accessor c 0) value)))",
        "write",
        "(1 2)",
    );
}
#[test]
fn java_0559_externalr6rsregressiontest_bytevectorfillisavailablethroughbothstandardimports_1() {
    check(
        "ExternalR6rsRegressionTest#bytevectorFillIsAvailableThroughBothStandardImports/1 [输入 1]",
        "(import (rnrs base) (rnrs)) (let ((v (make-bytevector 3))) (bytevector-fill! v -1) v)",
        "write",
        "#vu8(255 255 255)",
    );
    check(
        "ExternalR6rsRegressionTest#bytevectorFillIsAvailableThroughBothStandardImports/1 [输入 2]",
        "(import (rnrs base) (rnrs bytevectors)) (let ((v (make-bytevector 3))) (bytevector-fill! v -1) v)",
        "write",
        "#vu8(255 255 255)",
    );
}
#[test]
fn java_0560_externalr6rsregressiontest_utf16mandatoryendiannesspreservesnoncharacters_1() {
    check(
        "ExternalR6rsRegressionTest#utf16MandatoryEndiannessPreservesNoncharacters/1",
        "(import (rnrs)) (map char->integer (list (string-ref (utf16->string #vu8(254 255) 'little #t) 0) (string-ref (utf16->string #vu8(255 254) 'big #t) 0) (string-ref (utf16->string #vu8(254 255) 'big #t) 0) (string-ref (utf16->string (string->utf16 (string (integer->char 65534)) 'little) 'little #t) 0) (string-ref (utf16->string #vu8(219 255 223 255) 'big #t) 0)))",
        "write",
        "(65534 65534 65279 65534 1114111)",
    );
}
#[test]
fn java_0561_externalr6rsregressiontest_utf16mandatoryendiannesspreservesnoncharacters_2() {
    check(
        "ExternalR6rsRegressionTest#utf16MandatoryEndiannessPreservesNoncharacters/2",
        "(import (rnrs)) (list (utf16->string #vu8(254 255 0 65) 'little) (utf16->string #vu8(255 254 65 0) 'big))",
        "write",
        "(\"A\" \"A\")",
    );
}
#[test]
fn java_0562_externalr6rsregressiontest_malformedutf16retainsfollowingscalarsandreplacementpolicy_1()
 {
    check(
        "ExternalR6rsRegressionTest#malformedUtf16RetainsFollowingScalarsAndReplacementPolicy/1",
        "(import (rnrs)) (map char->integer (string->list (utf16->string #vu8(216 0 0 65 220 0 0) 'big #t)))",
        "write",
        "(65533 65 65533 65533)",
    );
}
#[test]
fn java_0563_externalr6rsregressiontest_nonfinitedivisorsreturnconsistentnanpairs_1() {
    check(
        "ExternalR6rsRegressionTest#nonfiniteDivisorsReturnConsistentNanPairs/1 [输入 1]",
        "(import (rnrs)) (let ((y +nan.0)) (and (nan? (div 17 y)) (nan? (mod 17 y)) (nan? (div0 -17 y)) (nan? (mod0 -17 y)) (call-with-values (lambda () (div-and-mod 17 y)) (lambda (q r) (and (nan? q) (nan? r)))) (call-with-values (lambda () (div0-and-mod0 -17 y)) (lambda (q r) (and (nan? q) (nan? r))))))",
        "write",
        "#t",
    );
    check(
        "ExternalR6rsRegressionTest#nonfiniteDivisorsReturnConsistentNanPairs/1 [输入 2]",
        "(import (rnrs)) (let ((y +inf.0)) (and (nan? (div 17 y)) (nan? (mod 17 y)) (nan? (div0 -17 y)) (nan? (mod0 -17 y)) (call-with-values (lambda () (div-and-mod 17 y)) (lambda (q r) (and (nan? q) (nan? r)))) (call-with-values (lambda () (div0-and-mod0 -17 y)) (lambda (q r) (and (nan? q) (nan? r))))))",
        "write",
        "#t",
    );
    check(
        "ExternalR6rsRegressionTest#nonfiniteDivisorsReturnConsistentNanPairs/1 [输入 3]",
        "(import (rnrs)) (let ((y -inf.0)) (and (nan? (div 17 y)) (nan? (mod 17 y)) (nan? (div0 -17 y)) (nan? (mod0 -17 y)) (call-with-values (lambda () (div-and-mod 17 y)) (lambda (q r) (and (nan? q) (nan? r)))) (call-with-values (lambda () (div0-and-mod0 -17 y)) (lambda (q r) (and (nan? q) (nan? r))))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0564_externalr6rsregressiontest_nonfinitedivisorsreturnconsistentnanpairs_2() {
    check(
        "ExternalR6rsRegressionTest#nonfiniteDivisorsReturnConsistentNanPairs/2 [输入 1]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (div +inf.0 1) #f)",
        "write",
        "#t",
    );
    check(
        "ExternalR6rsRegressionTest#nonfiniteDivisorsReturnConsistentNanPairs/2 [输入 2]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (div -inf.0 1) #f)",
        "write",
        "#t",
    );
    check(
        "ExternalR6rsRegressionTest#nonfiniteDivisorsReturnConsistentNanPairs/2 [输入 3]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (div +nan.0 1) #f)",
        "write",
        "#t",
    );
    check(
        "ExternalR6rsRegressionTest#nonfiniteDivisorsReturnConsistentNanPairs/2 [输入 4]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (div 1 0) #f)",
        "write",
        "#t",
    );
    check(
        "ExternalR6rsRegressionTest#nonfiniteDivisorsReturnConsistentNanPairs/2 [输入 5]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (div 1 0.0) #f)",
        "write",
        "#t",
    );
    check(
        "ExternalR6rsRegressionTest#nonfiniteDivisorsReturnConsistentNanPairs/2 [输入 6]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (div 0 -0.0) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0565_externalr6rsregressiontest_textualpositionprintingdoesnotrevealcallbackcookieorbreakseeking_1()
 {
    check(
        "ExternalR6rsRegressionTest#textualPositionPrintingDoesNotRevealCallbackCookieOrBreakSeeking/1",
        "(import (rnrs)) (let* ((cookie (list 'private)) (restored #f) (p (make-custom-textual-input-port \"p\" (lambda args 0) (lambda () cookie) (lambda (x) (set! restored (eq? x cookie))) #f)) (position (port-position p))) (set-port-position! p position) (list position restored))",
        "write",
        "(#<custom-port-position> #t)",
    );
}
#[test]
fn java_0566_externalr6rsregressiontest_textualpositionprintingdoesnotrevealcallbackcookieorbreakseeking_2()
 {
    check(
        "ExternalR6rsRegressionTest#textualPositionPrintingDoesNotRevealCallbackCookieOrBreakSeeking/2",
        "(import (rnrs)) (let ((p (make-custom-textual-output-port \"p\" (lambda (s start count) count) (lambda () 0) #f #f))) (call-with-string-output-port (lambda (out) (write (port-position p) out))))",
        "write",
        "\"#<custom-port-position>\"",
    );
}
#[test]
fn java_0567_fibertest_asynchostbodiesandcleanuphookscannotrecursivelyenterthevm_4() {
    check(
        "FiberTest#asyncHostBodiesAndCleanupHooksCannotRecursivelyEnterTheVm/4",
        "42",
        "write",
        "42",
    );
}
#[test]
fn java_0568_fileporttest_existencedeletionandinvalidnamesproduceschemeconditions_2() {
    check(
        "FilePortTest#existenceDeletionAndInvalidNamesProduceSchemeConditions/2",
        "(import (rnrs)) (guard (c ((i/o-filename-error? c) #t)) (open-input-file \"bad\\x0;name\"))",
        "write",
        "#t",
    );
}
#[test]
fn java_0569_fileprogramcontracttest_fileandprogramprocedurescheckeverypubliccallshape_1() {
    check(
        "FileProgramContractTest#fileAndProgramProceduresCheckEveryPublicCallShape/1 [输入 1]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (file-exists?) #f)",
        "write",
        "#t",
    );
    check(
        "FileProgramContractTest#fileAndProgramProceduresCheckEveryPublicCallShape/1 [输入 2]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (file-exists? #f #f) #f)",
        "write",
        "#t",
    );
    check(
        "FileProgramContractTest#fileAndProgramProceduresCheckEveryPublicCallShape/1 [输入 3]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (file-exists? #f) #f)",
        "write",
        "#t",
    );
    check(
        "FileProgramContractTest#fileAndProgramProceduresCheckEveryPublicCallShape/1 [输入 4]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (file-exists? 'x) #f)",
        "write",
        "#t",
    );
    check(
        "FileProgramContractTest#fileAndProgramProceduresCheckEveryPublicCallShape/1 [输入 5]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (delete-file) #f)",
        "write",
        "#t",
    );
    check(
        "FileProgramContractTest#fileAndProgramProceduresCheckEveryPublicCallShape/1 [输入 6]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (delete-file #f #f) #f)",
        "write",
        "#t",
    );
    check(
        "FileProgramContractTest#fileAndProgramProceduresCheckEveryPublicCallShape/1 [输入 7]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (delete-file #f) #f)",
        "write",
        "#t",
    );
    check(
        "FileProgramContractTest#fileAndProgramProceduresCheckEveryPublicCallShape/1 [输入 8]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (delete-file 'x) #f)",
        "write",
        "#t",
    );
    check(
        "FileProgramContractTest#fileAndProgramProceduresCheckEveryPublicCallShape/1 [输入 9]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (command-line #f) #f)",
        "write",
        "#t",
    );
    check(
        "FileProgramContractTest#fileAndProgramProceduresCheckEveryPublicCallShape/1 [输入 10]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) (exit #t #f) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0570_fileprogramcontracttest_exitterminatesonlyitsownevaluationandusesdocumentedstatustranslation_4()
 {
    check(
        "FileProgramContractTest#exitTerminatesOnlyItsOwnEvaluationAndUsesDocumentedStatusTranslation/4",
        "(import (rnrs)) (and (pair? (command-line)) (for-all string? (command-line)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0571_fixnumtest_rangeandpredicatesareexactandfixedacrosshosts_1() {
    check(
        "FixnumTest#rangeAndPredicatesAreExactAndFixedAcrossHosts/1",
        "(import (rnrs)) (list (fixnum-width) (least-fixnum) (greatest-fixnum) (fixnum? (least-fixnum)) (fixnum? (greatest-fixnum)) (fixnum? (+ (greatest-fixnum) 1)) (fixnum? (- (least-fixnum) 1)) (fixnum? 1.0))",
        "write",
        "(61 -1152921504606846976 1152921504606846975 #t #t #f #f #f)",
    );
}
#[test]
fn java_0572_fixnumtest_rangeandpredicatesareexactandfixedacrosshosts_2() {
    check(
        "FixnumTest#rangeAndPredicatesAreExactAndFixedAcrossHosts/2",
        "(import (rnrs)) (list (fx=? 1 1 1) (fx<? 1 2 3) (fx>? 3 2 1) (fx<=? 1 1 2) (fx>=? 2 1 1) (fxzero? 0) (fxpositive? 1) (fxnegative? -1) (fxodd? -3) (fxeven? -4) (fxmin 8 -3 9) (fxmax 8 -3 9))",
        "write",
        "(#t #t #t #t #t #t #t #t #t #t -3 9)",
    );
}
#[test]
fn java_0573_fixnumtest_arithmeticneversilentlywrapsandusesthespecifiedconditiontypes_1() {
    check(
        "FixnumTest#arithmeticNeverSilentlyWrapsAndUsesTheSpecifiedConditionTypes/1",
        "(import (rnrs)) (list (fx+ 3 5) (fx* 3 5) (fx- 3 5) (fx- 3) (guard (c ((implementation-restriction-violation? c) #t)) (fx+ (greatest-fixnum) 1)) (guard (c ((implementation-restriction-violation? c) #t)) (fx* (least-fixnum) -1)) (guard (c ((implementation-restriction-violation? c) #t)) (fx- (least-fixnum))) (guard (c ((implementation-restriction-violation? c) #t)) (fx- (least-fixnum) 1)) (guard (c ((assertion-violation? c) #t)) (fxdiv 1 0)))",
        "write",
        "(8 15 -2 -3 #t #t #t #t #t)",
    );
}
#[test]
fn java_0574_fixnumtest_signeddivisionandbalancedtiespreservetheequation_1() {
    check(
        "FixnumTest#signedDivisionAndBalancedTiesPreserveTheEquation/1",
        "(import (rnrs)) (list (call-with-values (lambda () (fxdiv-and-mod -13 4)) list) (call-with-values (lambda () (fxdiv-and-mod -13 -4)) list) (call-with-values (lambda () (fxdiv0-and-mod0 -13 4)) list) (call-with-values (lambda () (fxdiv0-and-mod0 -13 -4)) list) (call-with-values (lambda () (fxdiv0-and-mod0 6 4)) list) (call-with-values (lambda () (fxdiv0-and-mod0 6 -4)) list))",
        "write",
        "((-4 3) (4 3) (-3 -1) (3 -1) (2 -2) (-2 -2))",
    );
}
#[test]
fn java_0575_fixnumtest_signeddivisionandbalancedtiespreservetheequation_2() {
    check(
        "FixnumTest#signedDivisionAndBalancedTiesPreserveTheEquation/2",
        "(import (rnrs)) (list (fxdiv -13 4) (fxmod -13 4) (fxdiv0 -13 4) (fxmod0 -13 4))",
        "write",
        "(-4 3 -3 -1)",
    );
}
#[test]
fn java_0576_fixnumtest_signeddivisionandbalancedtiespreservetheequation_3() {
    check(
        "FixnumTest#signedDivisionAndBalancedTiesPreserveTheEquation/3",
        "(import (rnrs)) (list (fxmod (least-fixnum) -1) (fxmod0 (least-fixnum) -1) (guard (c ((implementation-restriction-violation? c) #t)) (fxdiv (least-fixnum) -1)))",
        "write",
        "(0 0 #t)",
    );
}
#[test]
fn java_0577_fixnumtest_carryresultsreconstructarbitraryprecisiontotals_1() {
    check(
        "FixnumTest#carryResultsReconstructArbitraryPrecisionTotals/1",
        "(import (rnrs)) (list (call-with-values (lambda () (fx+/carry (greatest-fixnum) 1 0)) list) (call-with-values (lambda () (fx-/carry (least-fixnum) 1 0)) list) (call-with-values (lambda () (fx*/carry 3 4 -12)) list))",
        "write",
        "((-1152921504606846976 1) (1152921504606846975 -1) (0 0))",
    );
}
#[test]
fn java_0578_fixnumtest_carryresultsreconstructarbitraryprecisiontotals_2() {
    check(
        "FixnumTest#carryResultsReconstructArbitraryPrecisionTotals/2",
        "(import (rnrs)) (define modulus (expt 2 (fixnum-width))) (define (check a b c) (let-values (((lo hi) (fx*/carry a b c))) (and (fixnum? lo) (fixnum? hi) (= (+ lo (* hi modulus)) (+ (* a b) c))))) (and (check (greatest-fixnum) (greatest-fixnum) (greatest-fixnum)) (check (least-fixnum) (least-fixnum) (least-fixnum)) (check (least-fixnum) (greatest-fixnum) (least-fixnum)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0579_fixnumtest_bitwiseoperationsincludesignbitandemptyidentities_1() {
    check(
        "FixnumTest#bitwiseOperationsIncludeSignBitAndEmptyIdentities/1",
        "(import (rnrs)) (list (fxand) (fxior) (fxxor) (fxnot 3) (fxand 7 3) (fxior 3 4) (fxxor 7 3) (fxif 3 5 6) (fxbit-count 7) (fxbit-count -4) (fxlength -8) (fxfirst-bit-set -4) (fxbit-set? -1 60) (fxcopy-bit 0 60 1) (fxcopy-bit -1 60 0))",
        "write",
        "(-1 0 0 -4 3 7 4 5 3 -3 3 2 #t -1152921504606846976 1152921504606846975)",
    );
}
#[test]
fn java_0580_fixnumtest_fieldsandshiftscheckallwidthrestrictions_1() {
    check(
        "FixnumTest#fieldsAndShiftsCheckAllWidthRestrictions/1",
        "(import (rnrs)) (list (fxbit-field #b1010010 1 4) (fxreverse-bit-field #b1010010 1 4) (fxrotate-bit-field #b1010 0 4 1) (fxcopy-bit-field 0 1 4 5) (fxarithmetic-shift -5 -1) (fxarithmetic-shift-right -5 1))",
        "write",
        "(1 88 5 10 -3 -3)",
    );
}
#[test]
fn java_0581_fixnumtest_fieldsandshiftscheckallwidthrestrictions_2() {
    check(
        "FixnumTest#fieldsAndShiftsCheckAllWidthRestrictions/2 [输入 1]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (fxbit-set? 1 61))",
        "write",
        "#t",
    );
    check(
        "FixnumTest#fieldsAndShiftsCheckAllWidthRestrictions/2 [输入 2]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (fxcopy-bit 0 1 2))",
        "write",
        "#t",
    );
    check(
        "FixnumTest#fieldsAndShiftsCheckAllWidthRestrictions/2 [输入 3]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (fxbit-field 1 0 61))",
        "write",
        "#t",
    );
    check(
        "FixnumTest#fieldsAndShiftsCheckAllWidthRestrictions/2 [输入 4]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (fxbit-field 1 3 2))",
        "write",
        "#t",
    );
    check(
        "FixnumTest#fieldsAndShiftsCheckAllWidthRestrictions/2 [输入 5]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (fxarithmetic-shift 1 61))",
        "write",
        "#t",
    );
    check(
        "FixnumTest#fieldsAndShiftsCheckAllWidthRestrictions/2 [输入 6]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (fxarithmetic-shift-left 1 -1))",
        "write",
        "#t",
    );
    check(
        "FixnumTest#fieldsAndShiftsCheckAllWidthRestrictions/2 [输入 7]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (fxrotate-bit-field 1 0 4 4))",
        "write",
        "#t",
    );
    check(
        "FixnumTest#fieldsAndShiftsCheckAllWidthRestrictions/2 [输入 8]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (fxrotate-bit-field 1 0 0 0))",
        "write",
        "#t",
    );
    check(
        "FixnumTest#fieldsAndShiftsCheckAllWidthRestrictions/2 [输入 9]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (fx+ 1 2.0))",
        "write",
        "#t",
    );
    check(
        "FixnumTest#fieldsAndShiftsCheckAllWidthRestrictions/2 [输入 10]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (fx<? 3 2 1.0))",
        "write",
        "#t",
    );
}
#[test]
fn java_0582_fixnumtest_fieldsandshiftscheckallwidthrestrictions_3() {
    check(
        "FixnumTest#fieldsAndShiftsCheckAllWidthRestrictions/3",
        "(import (rnrs)) (guard (c ((implementation-restriction-violation? c) #t)) (fxarithmetic-shift-left 1 60))",
        "write",
        "#t",
    );
}
#[test]
fn java_0583_flonumtest_conversionsroundexactlyathalfwayvaluesandsubnormalboundaries_1() {
    check(
        "FlonumTest#conversionsRoundExactlyAtHalfwayValuesAndSubnormalBoundaries/1",
        "(import (rnrs)) (list (flonum? 1) (flonum? 1.0) (real->flonum 1/2) (fixnum->flonum 3))",
        "write",
        "(#f #t 0.5 3.0)",
    );
}
#[test]
fn java_0584_flonumtest_ieeepredicateshandlesignedzeronanandallarguments_1() {
    check(
        "FlonumTest#ieeePredicatesHandleSignedZeroNaNAndAllArguments/1",
        "(import (rnrs)) (list (fl=? 0.0 -0.0) (fl<? 0.0 -0.0) (fl=? +nan.0 +nan.0) (fl>=? +nan.0 1.0) (flinteger? 3.0) (flzero? -0.0) (flnegative? -0.0) (flpositive? +nan.0) (flodd? -3.0) (fleven? 1e20) (flinfinite? +inf.0) (flnan? +nan.0))",
        "write",
        "(#t #f #f #f #t #t #f #f #t #t #t #t)",
    );
}
#[test]
fn java_0585_flonumtest_ieeepredicateshandlesignedzeronanandallarguments_2() {
    check(
        "FlonumTest#ieeePredicatesHandleSignedZeroNaNAndAllArguments/2",
        "(import (rnrs)) (list (fl>? 3.0 2.0 1.0) (fl<=? 1.0 1.0 2.0) (flfinite? 1.0) (flinteger? +inf.0))",
        "write",
        "(#t #t #t #f)",
    );
}
#[test]
fn java_0586_flonumtest_ieeepredicateshandlesignedzeronanandallarguments_3() {
    check(
        "FlonumTest#ieeePredicatesHandleSignedZeroNaNAndAllArguments/3 [输入 1]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (fl+ 1.0 2))",
        "write",
        "#t",
    );
    check(
        "FlonumTest#ieeePredicatesHandleSignedZeroNaNAndAllArguments/3 [输入 2]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (flodd? 1.5))",
        "write",
        "#t",
    );
    check(
        "FlonumTest#ieeePredicatesHandleSignedZeroNaNAndAllArguments/3 [输入 3]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (fleven? +inf.0))",
        "write",
        "#t",
    );
    check(
        "FlonumTest#ieeePredicatesHandleSignedZeroNaNAndAllArguments/3 [输入 4]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (fl<? 3.0 2.0 1))",
        "write",
        "#t",
    );
    check(
        "FlonumTest#ieeePredicatesHandleSignedZeroNaNAndAllArguments/3 [输入 5]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (flmax +nan.0 1))",
        "write",
        "#t",
    );
    check(
        "FlonumTest#ieeePredicatesHandleSignedZeroNaNAndAllArguments/3 [输入 6]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (fixnum->flonum (expt 2 100)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0587_flonumtest_arithmeticpreservesieeevaluesandvalidatesallinputs_1() {
    check(
        "FlonumTest#arithmeticPreservesIeeeValuesAndValidatesAllInputs/1",
        "(import (rnrs)) (list (fl+) (fl*) (fl+ 1.0 2.0 3.0) (fl* 2.0 3.0 4.0) (fl- 3.0) (fl- 1.0 2.0 3.0) (fl/ 2.0) (fl/ 12.0 3.0 2.0) (fl/ 1.0 0.0) (fl/ -1.0 0.0) (fl/ 0.0 0.0) (fl+ -0.0) (flabs -0.0))",
        "write",
        "(0.0 1.0 6.0 24.0 -3.0 -4.0 0.5 2.0 +inf.0 -inf.0 +nan.0 -0.0 0.0)",
    );
}
#[test]
fn java_0588_flonumtest_arithmeticpreservesieeevaluesandvalidatesallinputs_2() {
    check(
        "FlonumTest#arithmeticPreservesIeeeValuesAndValidatesAllInputs/2",
        "(import (rnrs)) (list (flmin 1.0 +nan.0) (flmin 0.0 -0.0) (flmax 0.0 -0.0))",
        "write",
        "(+nan.0 -0.0 0.0)",
    );
}
#[test]
fn java_0589_flonumtest_divisionusesexactoperandsbeforeroundingandreturnsmultiplevalues_1() {
    check(
        "FlonumTest#divisionUsesExactOperandsBeforeRoundingAndReturnsMultipleValues/1",
        "(import (rnrs)) (list (call-with-values (lambda () (fldiv-and-mod -13.0 4.0)) list) (call-with-values (lambda () (fldiv0-and-mod0 -13.0 -4.0)) list) (call-with-values (lambda () (fldiv0-and-mod0 6.0 4.0)) list) (fldiv -13.0 4.0) (flmod -13.0 4.0) (fldiv0 -13.0 4.0) (flmod0 -13.0 4.0) (fldiv 1.0 0.0))",
        "write",
        "((-4.0 3.0) (3.0 -1.0) (2.0 -2.0) -4.0 3.0 -3.0 -1.0 +nan.0)",
    );
}
#[test]
fn java_0590_flonumtest_rationalpartsandroundingincludeinfinitiesandnegativezero_1() {
    check(
        "FlonumTest#rationalPartsAndRoundingIncludeInfinitiesAndNegativeZero/1",
        "(import (rnrs)) (list (flnumerator 0.75) (fldenominator 0.75) (flnumerator -0.0) (fldenominator -0.0) (flnumerator +inf.0) (fldenominator -inf.0) (flfloor -3.2) (flceiling -3.2) (fltruncate -3.2) (flround 2.5) (flround 3.5) (flfloor +inf.0) (fltruncate +nan.0))",
        "write",
        "(3.0 4.0 -0.0 1.0 +inf.0 1.0 -4.0 -3.0 -3.0 2.0 4.0 +inf.0 +nan.0)",
    );
}
#[test]
fn java_0591_flonumtest_elementaryfunctionsandconditiontypesareavailable_1() {
    check(
        "FlonumTest#elementaryFunctionsAndConditionTypesAreAvailable/1",
        "(import (rnrs)) (list (flexp 0.0) (fllog 0.0) (flsin 0.0) (flcos 0.0) (fltan 0.0) (flasin 0.0) (flacos 1.0) (flatan 0.0) (fllog 4.0 2.0) (flsqrt -0.0) (flexpt 2.0 3.0) (flsqrt -1.0))",
        "write",
        "(1.0 -inf.0 0.0 1.0 0.0 0.0 0.0 0.0 2.0 -0.0 8.0 +nan.0)",
    );
}
#[test]
fn java_0592_flonumtest_elementaryfunctionsandconditiontypesareavailable_2() {
    check(
        "FlonumTest#elementaryFunctionsAndConditionTypesAreAvailable/2",
        "(import (rnrs)) (fl<? 1.5 (flatan 1.0 0.0) 1.6)",
        "write",
        "#t",
    );
}
#[test]
fn java_0593_flonumtest_elementaryfunctionsandconditiontypesareavailable_3() {
    check(
        "FlonumTest#elementaryFunctionsAndConditionTypesAreAvailable/3",
        "(import (rnrs)) (define c (make-no-infinities-violation)) (list (no-infinities-violation? c) (implementation-restriction-violation? c) (no-nans-violation? (make-no-nans-violation)))",
        "write",
        "(#t #t #t)",
    );
}
#[test]
fn java_0594_generalsemanticstest_unspecifiedresultssucceedwithoutdependingontheirvalueorcount_1() {
    check(
        "GeneralSemanticsTest#unspecifiedResultsSucceedWithoutDependingOnTheirValueOrCount/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define (ignore thunk) (call-with-values thunk (lambda ignored #t))) (define n 0) (define p (cons 1 2)) (define v (vector 1)) (define s (string #\\a)) (define b (make-bytevector 1)) (define h (make-eq-hashtable)) (define-record-type cell (fields (mutable item))) (define r (make-cell 1)) (and (ignore (lambda () (set! n 42))) (= n 42) (ignore (lambda () (set-car! p 40))) (ignore (lambda () (set-cdr! p 2))) (= (+ (car p) (cdr p)) 42) (ignore (lambda () (vector-set! v 0 42))) (= (vector-ref v 0) 42) (ignore (lambda () (string-set! s 0 #\\z))) (string=? s \"z\") (ignore (lambda () (bytevector-u8-set! b 0 42))) (= (bytevector-u8-ref b 0) 42) (ignore (lambda () (cell-item-set! r 42))) (= (cell-item r) 42) (ignore (lambda () (hashtable-set! h 'k 42))) (= (hashtable-ref h 'k #f) 42) (ignore (lambda () (hashtable-delete! h 'k))) (zero? (hashtable-size h)) (ignore (lambda () (hashtable-clear! h))) (let-values (((q extract) (open-string-output-port))) (and (ignore (lambda () (put-string q \"ok\"))) (ignore (lambda () (flush-output-port q))) (string=? (extract) \"ok\") (ignore (lambda () (close-port q))))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0595_hashtablecontracttest_everycapacityandmutabilitycallshapehasthespecifiedmetadata_1() {
    check(
        "HashtableContractTest#everyCapacityAndMutabilityCallShapeHasTheSpecifiedMetadata/1 [输入 1]",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eq-hashtable)) (define a (hashtable-copy h)) (define b (hashtable-copy h #f)) (define c (hashtable-copy h #t)) (define d (hashtable-copy h 'true)) (hashtable-set! c 'x 42) (hashtable-clear! c) (hashtable-clear! c 0) (list (hashtable? h) (hashtable-size h) (hashtable-mutable? h) (hashtable-mutable? a) (hashtable-mutable? b) (hashtable-mutable? c) (hashtable-mutable? d) (hashtable-size c))",
        "write",
        "(#t 0 #t #f #f #t #t 0)",
    );
    check(
        "HashtableContractTest#everyCapacityAndMutabilityCallShapeHasTheSpecifiedMetadata/1 [输入 2]",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eq-hashtable 0)) (define a (hashtable-copy h)) (define b (hashtable-copy h #f)) (define c (hashtable-copy h #t)) (define d (hashtable-copy h 'true)) (hashtable-set! c 'x 42) (hashtable-clear! c) (hashtable-clear! c 0) (list (hashtable? h) (hashtable-size h) (hashtable-mutable? h) (hashtable-mutable? a) (hashtable-mutable? b) (hashtable-mutable? c) (hashtable-mutable? d) (hashtable-size c))",
        "write",
        "(#t 0 #t #f #f #t #t 0)",
    );
    check(
        "HashtableContractTest#everyCapacityAndMutabilityCallShapeHasTheSpecifiedMetadata/1 [输入 3]",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eqv-hashtable)) (define a (hashtable-copy h)) (define b (hashtable-copy h #f)) (define c (hashtable-copy h #t)) (define d (hashtable-copy h 'true)) (hashtable-set! c 'x 42) (hashtable-clear! c) (hashtable-clear! c 0) (list (hashtable? h) (hashtable-size h) (hashtable-mutable? h) (hashtable-mutable? a) (hashtable-mutable? b) (hashtable-mutable? c) (hashtable-mutable? d) (hashtable-size c))",
        "write",
        "(#t 0 #t #f #f #t #t 0)",
    );
    check(
        "HashtableContractTest#everyCapacityAndMutabilityCallShapeHasTheSpecifiedMetadata/1 [输入 4]",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eqv-hashtable 17)) (define a (hashtable-copy h)) (define b (hashtable-copy h #f)) (define c (hashtable-copy h #t)) (define d (hashtable-copy h 'true)) (hashtable-set! c 'x 42) (hashtable-clear! c) (hashtable-clear! c 0) (list (hashtable? h) (hashtable-size h) (hashtable-mutable? h) (hashtable-mutable? a) (hashtable-mutable? b) (hashtable-mutable? c) (hashtable-mutable? d) (hashtable-size c))",
        "write",
        "(#t 0 #t #f #f #t #t 0)",
    );
    check(
        "HashtableContractTest#everyCapacityAndMutabilityCallShapeHasTheSpecifiedMetadata/1 [输入 5]",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-hashtable symbol-hash eq?)) (define a (hashtable-copy h)) (define b (hashtable-copy h #f)) (define c (hashtable-copy h #t)) (define d (hashtable-copy h 'true)) (hashtable-set! c 'x 42) (hashtable-clear! c) (hashtable-clear! c 0) (list (hashtable? h) (hashtable-size h) (hashtable-mutable? h) (hashtable-mutable? a) (hashtable-mutable? b) (hashtable-mutable? c) (hashtable-mutable? d) (hashtable-size c))",
        "write",
        "(#t 0 #t #f #f #t #t 0)",
    );
    check(
        "HashtableContractTest#everyCapacityAndMutabilityCallShapeHasTheSpecifiedMetadata/1 [输入 6]",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-hashtable symbol-hash eq? 0)) (define a (hashtable-copy h)) (define b (hashtable-copy h #f)) (define c (hashtable-copy h #t)) (define d (hashtable-copy h 'true)) (hashtable-set! c 'x 42) (hashtable-clear! c) (hashtable-clear! c 0) (list (hashtable? h) (hashtable-size h) (hashtable-mutable? h) (hashtable-mutable? a) (hashtable-mutable? b) (hashtable-mutable? c) (hashtable-mutable? d) (hashtable-size c))",
        "write",
        "(#t 0 #t #f #f #t #t 0)",
    );
}
#[test]
fn java_0596_hashtablecontracttest_everycapacityandmutabilitycallshapehasthespecifiedmetadata_2() {
    check(
        "HashtableContractTest#everyCapacityAndMutabilityCallShapeHasTheSpecifiedMetadata/2",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-hashtable symbol-hash eq?)) (list (eq? eq? (hashtable-equivalence-function (make-eq-hashtable))) (hashtable-hash-function (make-eq-hashtable)) (eq? eqv? (hashtable-equivalence-function (make-eqv-hashtable))) (hashtable-hash-function (make-eqv-hashtable)) (eq? symbol-hash (hashtable-hash-function (hashtable-copy h))) (eq? eq? (hashtable-equivalence-function (hashtable-copy h))))",
        "write",
        "(#t #f #t #f #t #t)",
    );
}
#[test]
fn java_0597_hashtablecontracttest_allmutationshapesrejectimmutabletableswithoutchangingtheoriginal_1()
 {
    check(
        "HashtableContractTest#allMutationShapesRejectImmutableTablesWithoutChangingTheOriginal/1 [输入 1]",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eq-hashtable)) (hashtable-set! h 'key 42) (define c (hashtable-copy h)) (list (guard (x ((assertion-violation? x) #t)) (hashtable-set! c 'new 1) #f) (hashtable-size c) (hashtable-ref c 'key #f) (hashtable-size h) (hashtable-ref h 'key #f))",
        "write",
        "(#t 1 42 1 42)",
    );
    check(
        "HashtableContractTest#allMutationShapesRejectImmutableTablesWithoutChangingTheOriginal/1 [输入 2]",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eq-hashtable)) (hashtable-set! h 'key 42) (define c (hashtable-copy h)) (list (guard (x ((assertion-violation? x) #t)) (hashtable-set! c 'key 1) #f) (hashtable-size c) (hashtable-ref c 'key #f) (hashtable-size h) (hashtable-ref h 'key #f))",
        "write",
        "(#t 1 42 1 42)",
    );
    check(
        "HashtableContractTest#allMutationShapesRejectImmutableTablesWithoutChangingTheOriginal/1 [输入 3]",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eq-hashtable)) (hashtable-set! h 'key 42) (define c (hashtable-copy h)) (list (guard (x ((assertion-violation? x) #t)) (hashtable-delete! c 'missing) #f) (hashtable-size c) (hashtable-ref c 'key #f) (hashtable-size h) (hashtable-ref h 'key #f))",
        "write",
        "(#t 1 42 1 42)",
    );
    check(
        "HashtableContractTest#allMutationShapesRejectImmutableTablesWithoutChangingTheOriginal/1 [输入 4]",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eq-hashtable)) (hashtable-set! h 'key 42) (define c (hashtable-copy h)) (list (guard (x ((assertion-violation? x) #t)) (hashtable-delete! c 'key) #f) (hashtable-size c) (hashtable-ref c 'key #f) (hashtable-size h) (hashtable-ref h 'key #f))",
        "write",
        "(#t 1 42 1 42)",
    );
    check(
        "HashtableContractTest#allMutationShapesRejectImmutableTablesWithoutChangingTheOriginal/1 [输入 5]",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eq-hashtable)) (hashtable-set! h 'key 42) (define c (hashtable-copy h)) (list (guard (x ((assertion-violation? x) #t)) (hashtable-clear! c) #f) (hashtable-size c) (hashtable-ref c 'key #f) (hashtable-size h) (hashtable-ref h 'key #f))",
        "write",
        "(#t 1 42 1 42)",
    );
    check(
        "HashtableContractTest#allMutationShapesRejectImmutableTablesWithoutChangingTheOriginal/1 [输入 6]",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eq-hashtable)) (hashtable-set! h 'key 42) (define c (hashtable-copy h)) (list (guard (x ((assertion-violation? x) #t)) (hashtable-clear! c 0) #f) (hashtable-size c) (hashtable-ref c 'key #f) (hashtable-size h) (hashtable-ref h 'key #f))",
        "write",
        "(#t 1 42 1 42)",
    );
    check(
        "HashtableContractTest#allMutationShapesRejectImmutableTablesWithoutChangingTheOriginal/1 [输入 7]",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eq-hashtable)) (hashtable-set! h 'key 42) (define c (hashtable-copy h)) (list (guard (x ((assertion-violation? x) #t)) (hashtable-update! c 'key (lambda (x) 1) 0) #f) (hashtable-size c) (hashtable-ref c 'key #f) (hashtable-size h) (hashtable-ref h 'key #f))",
        "write",
        "(#t 1 42 1 42)",
    );
    check(
        "HashtableContractTest#allMutationShapesRejectImmutableTablesWithoutChangingTheOriginal/1 [输入 8]",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eq-hashtable)) (hashtable-set! h 'key 42) (define c (hashtable-copy h)) (list (guard (x ((assertion-violation? x) #t)) (hashtable-update! c 'missing (lambda (x) 1) 0) #f) (hashtable-size c) (hashtable-ref c 'key #f) (hashtable-size h) (hashtable-ref h 'key #f))",
        "write",
        "(#t 1 42 1 42)",
    );
}
#[test]
fn java_0598_hashtablecontracttest_tableparametersconstructorsandhashfunctiondomainsarechecked_1() {
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 1]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (make-hashtable 1 eq?) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 2]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (make-hashtable symbol-hash #f) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 3]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (make-eq-hashtable -1) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 4]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (make-eqv-hashtable 1.0) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 5]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (make-hashtable symbol-hash eq? 1/2) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 6]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-size #f) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 7]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-ref #f 'x 0) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 8]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-set! #f 'x 0) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 9]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-delete! #f 'x) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 10]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-contains? #f 'x) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 11]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-update! #f 'x values 0) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 12]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-copy #f) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 13]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-copy #f #t) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 14]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-clear! #f) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 15]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-clear! (make-eq-hashtable) -1) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 16]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-keys #f) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 17]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-entries #f) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 18]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-equivalence-function #f) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 19]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-hash-function #f) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 20]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-mutable? #f) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 21]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-update! (make-eq-hashtable) 'x 1 0) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 22]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (string-hash 'x) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 23]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (string-ci-hash #f) #f)",
        "write",
        "#t",
    );
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/1 [输入 24]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (symbol-hash \"x\") #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0599_hashtablecontracttest_tableparametersconstructorsandhashfunctiondomainsarechecked_2() {
    check(
        "HashtableContractTest#tableParametersConstructorsAndHashFunctionDomainsAreChecked/2",
        "(import (rnrs) (rnrs mutable-pairs)) (list (hashtable? #f) (hashtable? '()) (hashtable? '#()) (hashtable? (make-eq-hashtable)))",
        "write",
        "(#f #f #f #t)",
    );
}
#[test]
fn java_0600_hashtablecontracttest_unboundedhashvaluestruthresultsandfalsedefaultsdonotloseentries_1()
 {
    check(
        "HashtableContractTest#unboundedHashValuesTruthResultsAndFalseDefaultsDoNotLoseEntries/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define hash (lambda (x) 999999999999999999999999999999999999)) (define same (lambda (a b) (if (eq? a b) 'yes #f))) (define h (make-hashtable hash same)) (define default (lambda () (raise 'called))) (hashtable-set! h 'false #f) (hashtable-set! h 'other 40) (hashtable-update! h 'other (lambda (x) (+ x 2)) default) (list (hashtable-size h) (hashtable-contains? h 'false) (hashtable-ref h 'false default) (eq? default (hashtable-ref h 'missing default)) (eq? hash (hashtable-hash-function h)) (hashtable-ref h 'other 0))",
        "write",
        "(2 #t #f #t #t 42)",
    );
}
#[test]
fn java_0601_hashtablecontracttest_entrieskeysandshallowcopieskeepcorrespondencewithoutstoragealiasing_1()
 {
    check(
        "HashtableContractTest#entriesKeysAndShallowCopiesKeepCorrespondenceWithoutStorageAliasing/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eqv-hashtable)) (define shared (vector 42)) (hashtable-set! h 1 shared) (hashtable-set! h 2 20) (hashtable-set! h 3 30) (define copy (hashtable-copy h #t)) (define keys (hashtable-keys h)) (let-values (((ks vs) (hashtable-entries h))) (let ((ok (for-all (lambda (k v) (eqv? v (hashtable-ref h k #f))) (vector->list ks) (vector->list vs)))) (vector-set! ks 0 'changed) (vector-set! vs 0 #f) (vector-set! keys 0 'changed) (hashtable-clear! h) (vector-set! shared 0 99) (list ok (hashtable-contains? copy 1) (eq? shared (hashtable-ref copy 1 #f)) (hashtable-size copy) (hashtable-size h) (vector-ref (hashtable-ref copy 1 #f) 0))))",
        "write",
        "(#t #t #t 3 0 99)",
    );
}
#[test]
fn java_0602_hashtablecontracttest_standardhashesagreewiththeirequivalencepredicatesandterminateoncycles_1()
 {
    check(
        "HashtableContractTest#standardHashesAgreeWithTheirEquivalencePredicatesAndTerminateOnCycles/1 [输入 1]",
        "(import (rnrs) (rnrs mutable-pairs)) (define s \"\") (define t (string-copy s)) (list (= (string-hash s) (string-hash t)) (= (string-ci-hash s) (string-ci-hash (string-foldcase s))) (= (symbol-hash (string->symbol s)) (symbol-hash (string->symbol t))))",
        "write",
        "(#t #t #t)",
    );
    check(
        "HashtableContractTest#standardHashesAgreeWithTheirEquivalencePredicatesAndTerminateOnCycles/1 [输入 2]",
        "(import (rnrs) (rnrs mutable-pairs)) (define s \"abc\") (define t (string-copy s)) (list (= (string-hash s) (string-hash t)) (= (string-ci-hash s) (string-ci-hash (string-foldcase s))) (= (symbol-hash (string->symbol s)) (symbol-hash (string->symbol t))))",
        "write",
        "(#t #t #t)",
    );
    check(
        "HashtableContractTest#standardHashesAgreeWithTheirEquivalencePredicatesAndTerminateOnCycles/1 [输入 3]",
        "(import (rnrs) (rnrs mutable-pairs)) (define s \"A\\xDF;\\x3A3;\") (define t (string-copy s)) (list (= (string-hash s) (string-hash t)) (= (string-ci-hash s) (string-ci-hash (string-foldcase s))) (= (symbol-hash (string->symbol s)) (symbol-hash (string->symbol t))))",
        "write",
        "(#t #t #t)",
    );
    check(
        "HashtableContractTest#standardHashesAgreeWithTheirEquivalencePredicatesAndTerminateOnCycles/1 [输入 4]",
        "(import (rnrs) (rnrs mutable-pairs)) (define s \"\\x1F600;\\x10400;\") (define t (string-copy s)) (list (= (string-hash s) (string-hash t)) (= (string-ci-hash s) (string-ci-hash (string-foldcase s))) (= (symbol-hash (string->symbol s)) (symbol-hash (string->symbol t))))",
        "write",
        "(#t #t #t)",
    );
}
#[test]
fn java_0603_hashtablecontracttest_standardhashesagreewiththeirequivalencepredicatesandterminateoncycles_2()
 {
    check(
        "HashtableContractTest#standardHashesAgreeWithTheirEquivalencePredicatesAndTerminateOnCycles/2",
        "(import (rnrs) (rnrs mutable-pairs)) (define a (cons (vector 1 \"x\") '())) (define b (list (vector 1 (string #\\x)) (vector 1 (string #\\x)))) (set-cdr! a a) (set-cdr! (cdr b) b) (list (equal? a b) (= (equal-hash a) (equal-hash b)) (let ((n (equal-hash a))) (and (integer? n) (exact? n) (>= n 0))))",
        "write",
        "(#t #t #t)",
    );
}
#[test]
fn java_0604_hashtablecontracttest_hashequivalenceandupdatecallbacksresumethroughcontinuableexceptions_1()
 {
    check(
        "HashtableContractTest#hashEquivalenceAndUpdateCallbacksResumeThroughContinuableExceptions/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-hashtable (lambda (x) (raise-continuable 'hash)) (lambda (a b) (raise-continuable 'equal)))) (with-exception-handler (lambda (c) (case c ((hash) 0) ((equal) 'yes) ((update) 42) (else (raise c)))) (lambda () (hashtable-set! h 'a 1) (hashtable-update! h 'b (lambda (n) (raise-continuable 'update)) 0) (list (hashtable-ref h 'a #f) (hashtable-ref h 'b #f) (hashtable-size h))))",
        "write",
        "(42 42 1)",
    );
}
#[test]
fn java_0605_hashtabletest_identitytablespreservekeysanddistinguishfreshobjects_1() {
    check(
        "HashtableTest#identityTablesPreserveKeysAndDistinguishFreshObjects/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eq-hashtable 8)) (define a (list 1)) (define b (list 1)) (hashtable-set! h a 'first) (hashtable-set! h b 'second) (list (hashtable? h) (hashtable-size h) (hashtable-ref h a #f) (hashtable-ref h b #f) (hashtable-ref h (list 1) 'missing) (eq? eq? (hashtable-equivalence-function h)) (hashtable-hash-function h))",
        "write",
        "(#t 2 first second missing #t #f)",
    );
}
#[test]
fn java_0606_hashtabletest_identitytablespreservekeysanddistinguishfreshobjects_2() {
    check(
        "HashtableTest#identityTablesPreserveKeysAndDistinguishFreshObjects/2",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eq-hashtable)) (hashtable-set! h (string->symbol \"a\") 'symbol) (hashtable-set! h (integer->char 65) 'character) (list (hashtable-ref h 'a #f) (hashtable-ref h #\\A #f))",
        "write",
        "(symbol character)",
    );
}
#[test]
fn java_0607_hashtabletest_eqvtableshandlenumbersandinexactsignedzero_1() {
    check(
        "HashtableTest#eqvTablesHandleNumbersAndInexactSignedZero/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eqv-hashtable)) (hashtable-set! h (+ 1 1) 'exact) (hashtable-set! h 2.0 'inexact) (hashtable-set! h 0.0 'positive) (hashtable-set! h -0.0 'negative) (list (hashtable-ref h 2 #f) (hashtable-ref h 2.0 #f) (hashtable-ref h 0.0 #f) (hashtable-ref h -0.0 #f) (eq? eqv? (hashtable-equivalence-function h)) (hashtable-hash-function h))",
        "write",
        "(exact inexact positive negative #t #f)",
    );
}
#[test]
fn java_0608_hashtabletest_customcallbackshandlecollisionsreplacementanddeletion_1() {
    check(
        "HashtableTest#customCallbacksHandleCollisionsReplacementAndDeletion/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define hash (lambda (key) 0)) (define h (make-hashtable hash string=? 1)) (define n (begin (hashtable-set! h \"a\" 1) (hashtable-set! h \"b\" 2) (hashtable-set! h \"c\" 3) (hashtable-set! h (string #\\b) 20) (hashtable-size h))) (define b (hashtable-ref h \"b\" #f)) (define yes (hashtable-contains? h \"c\")) (define no (hashtable-contains? h \"d\")) (hashtable-delete! h \"a\") (hashtable-delete! h \"d\") (list n b yes no (hashtable-size h) (hashtable-ref h \"a\" 'missing) (eq? hash (hashtable-hash-function h)))",
        "write",
        "(3 20 #t #f 2 missing #t)",
    );
}
#[test]
fn java_0609_hashtabletest_updaterunsonceandmissingdefaultisavalue_1() {
    check(
        "HashtableTest#updateRunsOnceAndMissingDefaultIsAValue/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eqv-hashtable)) (define calls 0) (define default (lambda () (raise 'must-not-call))) (hashtable-set! h 0 default) (hashtable-update! h 1 (lambda (n) (set! calls (+ calls 1)) (+ n 1)) 10) (hashtable-update! h 1 (lambda (n) (set! calls (+ calls 1)) (- n 6)) 10) (list calls 11 (hashtable-ref h 1 #f) (eq? default (hashtable-ref h 0 #f)))",
        "write",
        "(2 11 5 #t)",
    );
}
#[test]
fn java_0610_hashtabletest_copyisshallowindependentandimmutablebydefault_1() {
    check(
        "HashtableTest#copyIsShallowIndependentAndImmutableByDefault/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eq-hashtable)) (define v (vector 1)) (define copy (begin (hashtable-set! h 'a v) (hashtable-copy h))) (define writable (hashtable-copy copy #t)) (define (rejected thunk) (guard (c ((assertion-violation? c) #t)) (thunk) #f)) (define failures (list (rejected (lambda () (hashtable-set! copy 'a 2))) (rejected (lambda () (hashtable-delete! copy 'absent))) (rejected (lambda () (hashtable-clear! copy))) (rejected (lambda () (hashtable-update! copy 'a (lambda (x) 2) 0))))) (vector-set! v 0 9) (hashtable-set! writable 'a 2) (hashtable-clear! h 10) (append (list (hashtable-mutable? copy) (hashtable-mutable? writable)) failures (list (hashtable-ref writable 'a #f) (vector-ref (hashtable-ref copy 'a #f) 0) (hashtable-size h)))",
        "write",
        "(#f #t #t #t #t #t 2 9 0)",
    );
}
#[test]
fn java_0611_hashtabletest_entriesandkeysaresnapshotswithcorrespondingpositions_1() {
    check(
        "HashtableTest#entriesAndKeysAreSnapshotsWithCorrespondingPositions/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eqv-hashtable)) (define keys (begin (for-each (lambda (n) (hashtable-set! h n (* n 10))) '(1 2 3)) (hashtable-keys h))) (let-values (((ks vs) (hashtable-entries h))) (let ((correct (for-all (lambda (k v) (= (* k 10) v)) (vector->list ks) (vector->list vs)))) (hashtable-clear! h) (list correct (equal? (list-sort < (vector->list keys)) '(1 2 3)) (vector-length ks) (vector-length vs))))",
        "write",
        "(#t #t 3 3)",
    );
}
#[test]
fn java_0612_hashtabletest_structuralhashignoressharingandterminatesforbisimilarcycles_1() {
    check(
        "HashtableTest#structuralHashIgnoresSharingAndTerminatesForBisimilarCycles/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define a (cons 'x '())) (define b (list 'x 'x)) (define h (make-hashtable equal-hash equal?)) (define part (list 1 2)) (define shared (list part part)) (define fresh (list (list 1 2) (list 1 2))) (set-cdr! a a) (set-cdr! (cdr b) b) (hashtable-set! h a 'cycle) (hashtable-set! h shared 'shared) (list (= (equal-hash a) (equal-hash b)) (= (equal-hash shared) (equal-hash fresh)) (hashtable-ref h b #f) (hashtable-ref h fresh #f))",
        "write",
        "(#t #t cycle shared)",
    );
}
#[test]
fn java_0613_hashtabletest_structuralhashignoressharingandterminatesforbisimilarcycles_2() {
    check(
        "HashtableTest#structuralHashIgnoresSharingAndTerminatesForBisimilarCycles/2",
        "(import (rnrs) (rnrs mutable-pairs)) (= (equal-hash (vector #vu8(1 2) \"x\" 1/2)) (equal-hash (vector #vu8(1 2) (string #\\x) (/ 1 2))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0614_hashtabletest_invalidhashresultsandcallbackaritybecomeschemeconditions_1() {
    check(
        "HashtableTest#invalidHashResultsAndCallbackArityBecomeSchemeConditions/1 [输入 1]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-ref (make-hashtable (lambda (x) -1) eq?) 'x #f))",
        "write",
        "#t",
    );
    check(
        "HashtableTest#invalidHashResultsAndCallbackArityBecomeSchemeConditions/1 [输入 2]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-ref (make-hashtable (lambda (x) 1.0) eq?) 'x #f))",
        "write",
        "#t",
    );
    check(
        "HashtableTest#invalidHashResultsAndCallbackArityBecomeSchemeConditions/1 [输入 3]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-ref (make-hashtable (lambda (x) 'symbol) eq?) 'x #f))",
        "write",
        "#t",
    );
    check(
        "HashtableTest#invalidHashResultsAndCallbackArityBecomeSchemeConditions/1 [输入 4]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-ref (make-hashtable (lambda (x) (values)) eq?) 'x #f))",
        "write",
        "#t",
    );
    check(
        "HashtableTest#invalidHashResultsAndCallbackArityBecomeSchemeConditions/1 [输入 5]",
        "(import (rnrs) (rnrs mutable-pairs)) (guard (c ((assertion-violation? c) #t)) (hashtable-ref (make-hashtable (lambda (x) (values 1 2)) eq?) 'x #f))",
        "write",
        "#t",
    );
}
#[test]
fn java_0615_hashtabletest_invalidhashresultsandcallbackaritybecomeschemeconditions_2() {
    check(
        "HashtableTest#invalidHashResultsAndCallbackArityBecomeSchemeConditions/2",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-hashtable (lambda (x) 0) (lambda () #t))) (hashtable-set! h 'a 1) (guard (c ((assertion-violation? c) #t)) (hashtable-ref h 'b #f))",
        "write",
        "#t",
    );
}
#[test]
fn java_0616_hashtabletest_exceptionsandescapingcallbacksdonotpartiallycommittheoperation_1() {
    check(
        "HashtableTest#exceptionsAndEscapingCallbacksDoNotPartiallyCommitTheOperation/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define fail? #f) (define h (make-hashtable (lambda (x) (if fail? (raise 'failure) 0)) eq?)) (define caught (begin (hashtable-set! h 'a 1) (set! fail? #t) (guard (c (else 'caught)) (hashtable-set! h 'b 2)))) (define escape (begin (set! fail? #f) (call/cc (lambda (leave) (hashtable-update! h 'a (lambda (x) (leave 8)) 0))))) (list caught (hashtable-ref h 'a #f) (hashtable-size h) escape (hashtable-ref h 'a #f))",
        "write",
        "(caught 1 1 8 1)",
    );
}
#[test]
fn java_0617_hashtabletest_modifyingthetableinanycallbackisdetected_1() {
    check(
        "HashtableTest#modifyingTheTableInAnyCallbackIsDetected/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define mutate #f) (define h (make-hashtable (lambda (x) (when mutate (hashtable-clear! h)) 0) (lambda (a b) (when mutate (hashtable-clear! h)) (eq? a b)))) (define hash-failure (begin (hashtable-set! h 'a 1) (set! mutate #t) (guard (c ((assertion-violation? c) #t)) (hashtable-ref h 'a #f)))) (define eqh (make-hashtable (lambda (x) 0) (lambda (a b) (hashtable-clear! eqh) #t))) (define eq-failure (begin (hashtable-set! eqh 'a 1) (guard (c ((assertion-violation? c) #t)) (hashtable-ref eqh 'a #f)))) (define update-failure (begin (set! mutate #f) (hashtable-set! h 'a 1) (guard (c ((assertion-violation? c) #t)) (hashtable-update! h 'a (lambda (x) (hashtable-clear! h) 7) 0)))) (list hash-failure eq-failure update-failure (+ 1 (hashtable-size h)))",
        "write",
        "(#t #t #t 1)",
    );
}
#[test]
fn java_0618_hashtabletest_continuationreentrycannotusestaleentryafterawrite_1() {
    check(
        "HashtableTest#continuationReentryCannotUseStaleEntryAfterAWrite/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define h (make-eq-hashtable)) (define saved #f) (define phase 0) (let ((answer (guard (c ((assertion-violation? c) #t)) (hashtable-update! h 'a (lambda (x) (call/cc (lambda (k) (set! saved k) 7))) 0) #f))) (if (= phase 0) (begin (set! phase 1) (saved 99)) (list answer (hashtable-ref h 'a #f))))",
        "write",
        "(#t 7)",
    );
}
#[test]
fn java_0619_hashtabletest_continuationreentrycannotusestaleentryafterawrite_2() {
    check(
        "HashtableTest#continuationReentryCannotUseStaleEntryAfterAWrite/2",
        "(import (rnrs) (rnrs mutable-pairs)) (define saved #f) (define phase 0) (define h (make-hashtable (lambda (key) (call/cc (lambda (k) (set! saved k) 0))) eq?)) (let ((answer (guard (c ((assertion-violation? c) #t)) (hashtable-set! h 'a 1) #f))) (if (= phase 0) (begin (set! phase 1) (hashtable-clear! h) (saved 0)) (list answer (hashtable-size h))))",
        "write",
        "(#t 0)",
    );
}
#[test]
fn java_0620_hashtabletest_callbackloopusestheinstructionbudgetandprivatehelpersarenotexported_3() {
    check(
        "HashtableTest#callbackLoopUsesTheInstructionBudgetAndPrivateHelpersAreNotExported/3",
        "(import (rnrs) (rnrs mutable-pairs)) (%table-info 1)",
        "error",
        "compile",
    );
}
#[test]
fn java_0621_hashtabletest_callbackloopusestheinstructionbudgetandprivatehelpersarenotexported_4() {
    check(
        "HashtableTest#callbackLoopUsesTheInstructionBudgetAndPrivateHelpersAreNotExported/4",
        "(import (rnrs) (rnrs mutable-pairs)) (%table-info 1)",
        "error_any",
        "",
    );
}
#[test]
fn java_0622_identifiersyntaxprotocoltest_getternameisboundtotheactualkeywordinbothtransformerpaths_1()
 {
    check(
        "IdentifierSyntaxProtocolTest#getterNameIsBoundToTheActualKeywordInBothTransformerPaths/1 [输入 1]",
        "(import (rnrs)) (define-syntax name (identifier-syntax (id 'id) ((set! target value) 'target))) name",
        "write",
        "name",
    );
    check(
        "IdentifierSyntaxProtocolTest#getterNameIsBoundToTheActualKeywordInBothTransformerPaths/1 [输入 2]",
        "(import (rnrs)) (define-syntax name (let () (identifier-syntax (id 'id) ((set! target value) 'target)))) name",
        "write",
        "name",
    );
}
#[test]
fn java_0623_identifiersyntaxprotocoltest_getternameisboundtotheactualkeywordinbothtransformerpaths_2()
 {
    check(
        "IdentifierSyntaxProtocolTest#getterNameIsBoundToTheActualKeywordInBothTransformerPaths/2 [输入 1]",
        "(import (rnrs)) (define-syntax name (identifier-syntax (id 'id) ((set! target value) 'target))) (set! name 1)",
        "write",
        "name",
    );
    check(
        "IdentifierSyntaxProtocolTest#getterNameIsBoundToTheActualKeywordInBothTransformerPaths/2 [输入 2]",
        "(import (rnrs)) (define-syntax name (let () (identifier-syntax (id 'id) ((set! target value) 'target)))) (set! name 1)",
        "write",
        "name",
    );
}
#[test]
fn java_0624_identifiersyntaxprotocoltest_operatorgetterbindsitsnameandkeepseveryargument_1() {
    check(
        "IdentifierSyntaxProtocolTest#operatorGetterBindsItsNameAndKeepsEveryArgument/1 [输入 1]",
        "(import (rnrs)) (define-syntax alias (identifier-syntax (self (lambda args (cons 'self args))) ((set! target value) value))) (alias 1 2)",
        "write",
        "(alias 1 2)",
    );
    check(
        "IdentifierSyntaxProtocolTest#operatorGetterBindsItsNameAndKeepsEveryArgument/1 [输入 2]",
        "(import (rnrs)) (define-syntax alias (let () (identifier-syntax (self (lambda args (cons 'self args))) ((set! target value) value)))) (alias 1 2)",
        "write",
        "(alias 1 2)",
    );
}
#[test]
fn java_0625_identifiersyntaxprotocoltest_operatorgetterbindsitsnameandkeepseveryargument_2() {
    check(
        "IdentifierSyntaxProtocolTest#operatorGetterBindsItsNameAndKeepsEveryArgument/2 [输入 1]",
        "(import (rnrs)) (define-syntax alias (identifier-syntax (self (lambda args (cons 'self args))) ((set! target value) value))) (alias)",
        "write",
        "(alias)",
    );
    check(
        "IdentifierSyntaxProtocolTest#operatorGetterBindsItsNameAndKeepsEveryArgument/2 [输入 2]",
        "(import (rnrs)) (define-syntax alias (let () (identifier-syntax (self (lambda args (cons 'self args))) ((set! target value) value)))) (alias)",
        "write",
        "(alias)",
    );
}
#[test]
fn java_0626_identifiersyntaxprotocoltest_settertargetandrepeatedlistpatternsharetheinputcontext_1()
{
    check(
        "IdentifierSyntaxProtocolTest#setterTargetAndRepeatedListPatternShareTheInputContext/1 [输入 1]",
        "(import (rnrs)) (define-syntax items (identifier-syntax (_ #f) ((set! target (a ...)) (list 'target a ...)))) (list (set! items (10 20 30)) (set! items ()))",
        "write",
        "((items 10 20 30) (items))",
    );
    check(
        "IdentifierSyntaxProtocolTest#setterTargetAndRepeatedListPatternShareTheInputContext/1 [输入 2]",
        "(import (rnrs)) (define-syntax items (let () (identifier-syntax (_ #f) ((set! target (a ...)) (list 'target a ...))))) (list (set! items (10 20 30)) (set! items ()))",
        "write",
        "((items 10 20 30) (items))",
    );
}
#[test]
fn java_0627_identifiersyntaxprotocoltest_targetandvaluecannotintroducethesamepatternvariabletwice_1()
 {
    check(
        "IdentifierSyntaxProtocolTest#targetAndValueCannotIntroduceTheSamePatternVariableTwice/1 [输入 1]",
        "(import (rnrs)) (define-syntax value (identifier-syntax (_ 0) ((set! same (same ...)) (list same ...)))) 42",
        "error_any",
        "",
    );
    check(
        "IdentifierSyntaxProtocolTest#targetAndValueCannotIntroduceTheSamePatternVariableTwice/1 [输入 2]",
        "(import (rnrs)) (define-syntax value (let () (identifier-syntax (_ 0) ((set! same (same ...)) (list same ...))))) 42",
        "error_any",
        "",
    );
}
#[test]
fn java_0628_identifiersyntaxprotocoltest_targetandvaluecannotintroducethesamepatternvariabletwice_2()
 {
    check(
        "IdentifierSyntaxProtocolTest#targetAndValueCannotIntroduceTheSamePatternVariableTwice/2 [输入 1]",
        "(import (rnrs)) (define-syntax value (identifier-syntax (_ 0) ((set! same (same ...)) (list same ...)))) 42",
        "error",
        "syntax",
    );
    check(
        "IdentifierSyntaxProtocolTest#targetAndValueCannotIntroduceTheSamePatternVariableTwice/2 [输入 2]",
        "(import (rnrs)) (define-syntax value (let () (identifier-syntax (_ 0) ((set! same (same ...)) (list same ...))))) 42",
        "error",
        "syntax",
    );
}
#[test]
fn java_0629_identifiersyntaxprotocoltest_setterskeepusesiteexpressionsandevaluatethemonce_1() {
    check(
        "IdentifierSyntaxProtocolTest#settersKeepUseSiteExpressionsAndEvaluateThemOnce/1 [输入 1]",
        "(import (rnrs)) (define count 0) (define-syntax view (identifier-syntax (_ 0) ((set! target (expr)) (list 'target expr)))) (let ((expr 7)) (let ((result (set! view ((begin (set! count (+ count 1)) expr))))) (list result count)))",
        "write",
        "((view 7) 1)",
    );
    check(
        "IdentifierSyntaxProtocolTest#settersKeepUseSiteExpressionsAndEvaluateThemOnce/1 [输入 2]",
        "(import (rnrs)) (define count 0) (define-syntax view (let () (identifier-syntax (_ 0) ((set! target (expr)) (list 'target expr))))) (let ((expr 7)) (let ((result (set! view ((begin (set! count (+ count 1)) expr))))) (list result count)))",
        "write",
        "((view 7) 1)",
    );
}
#[test]
fn java_0630_identifiersyntaxprotocoltest_exportedandrenamedmacrosexposetheusesitenamethrougheval_1()
 {
    check(
        "IdentifierSyntaxProtocolTest#exportedAndRenamedMacrosExposeTheUseSiteNameThroughEval/1 [输入 1]",
        "(library (names) (export view) (import (rnrs)) (define-syntax view (identifier-syntax (id 'id) ((set! target (value)) (list 'target value)))))\n(import (rnrs) (rnrs eval) (rename (names) (view alias))) (define e (environment '(rnrs) '(rename (names) (view alias)))) (list alias (set! alias (42)) (eval 'alias e) (eval '(set! alias (9)) e))",
        "write",
        "(alias (alias 42) alias (alias 9))",
    );
    check(
        "IdentifierSyntaxProtocolTest#exportedAndRenamedMacrosExposeTheUseSiteNameThroughEval/1 [输入 2]",
        "(library (names) (export view) (import (rnrs)) (define-syntax view (let () (identifier-syntax (id 'id) ((set! target (value)) (list 'target value))))))\n(import (rnrs) (rnrs eval) (rename (names) (view alias))) (define e (environment '(rnrs) '(rename (names) (view alias)))) (list alias (set! alias (42)) (eval 'alias e) (eval '(set! alias (9)) e))",
        "write",
        "(alias (alias 42) alias (alias 9))",
    );
}
#[test]
fn java_0631_identifiersyntaxprotocoltest_settertemplatespreservemultiplevaluesandthetailposition_1()
 {
    check(
        "IdentifierSyntaxProtocolTest#setterTemplatesPreserveMultipleValuesAndTheTailPosition/1 [输入 1]",
        "(import (rnrs)) (define-syntax pair (identifier-syntax (_ 0) ((set! target (a b)) (values a b)))) (call-with-values (lambda () (set! pair (1 2))) list)",
        "write",
        "(1 2)",
    );
    check(
        "IdentifierSyntaxProtocolTest#setterTemplatesPreserveMultipleValuesAndTheTailPosition/1 [输入 2]",
        "(import (rnrs)) (define-syntax pair (let () (identifier-syntax (_ 0) ((set! target (a b)) (values a b))))) (call-with-values (lambda () (set! pair (1 2))) list)",
        "write",
        "(1 2)",
    );
}
#[test]
fn java_0632_identifiersyntaxprotocoltest_settertemplatespreservemultiplevaluesandthetailposition_2()
 {
    check(
        "IdentifierSyntaxProtocolTest#setterTemplatesPreserveMultipleValuesAndTheTailPosition/2 [输入 1]",
        "(import (rnrs)) (define-syntax recur (identifier-syntax (_ 0) ((set! target (n)) (loop n)))) (define (loop n) (if (= n 0) n (set! recur ((- n 1))))) (loop 10000)",
        "write",
        "0",
    );
    check(
        "IdentifierSyntaxProtocolTest#setterTemplatesPreserveMultipleValuesAndTheTailPosition/2 [输入 2]",
        "(import (rnrs)) (define-syntax recur (let () (identifier-syntax (_ 0) ((set! target (n)) (loop n))))) (define (loop n) (if (= n 0) n (set! recur ((- n 1))))) (loop 10000)",
        "write",
        "0",
    );
}
#[test]
fn java_0633_identifiersyntaxtest_simpleidentifiertemplatesreadthedefiningvariableandrejectassignments_1()
 {
    check(
        "IdentifierSyntaxTest#simpleIdentifierTemplatesReadTheDefiningVariableAndRejectAssignments/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define p (cons 4 5)) (define-syntax p.car (identifier-syntax (car p))) p.car",
        "write",
        "4",
    );
}
#[test]
fn java_0634_identifiersyntaxtest_simpleidentifiertemplatesreadthedefiningvariableandrejectassignments_2()
 {
    check(
        "IdentifierSyntaxTest#simpleIdentifierTemplatesReadTheDefiningVariableAndRejectAssignments/2",
        "(import (rnrs) (rnrs mutable-pairs)) (define p (cons 4 5)) (define-syntax p.car (identifier-syntax (car p))) (set! p.car 15)",
        "error",
        "compile",
    );
}
#[test]
fn java_0635_identifiersyntaxtest_variabletemplatesprovidereadandassignmentexpansion_1() {
    check(
        "IdentifierSyntaxTest#variableTemplatesProvideReadAndAssignmentExpansion/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define p (cons 4 5)) (define-syntax p.car (identifier-syntax (_ (car p)) ((set! _ e) (set-car! p e)))) (set! p.car 15) (list p.car p)",
        "write",
        "(15 (15 . 5))",
    );
}
#[test]
fn java_0636_identifiersyntaxtest_operatorusesexpandintocallsandkeeptheoriginalarguments_1() {
    check(
        "IdentifierSyntaxTest#operatorUsesExpandIntoCallsAndKeepTheOriginalArguments/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define-syntax f (identifier-syntax list)) (define-syntax g (identifier-syntax (lambda (x) (+ x 1)))) (list (f 1 2 3) (f) (g 41))",
        "write",
        "((1 2 3) () 42)",
    );
}
#[test]
fn java_0637_identifiersyntaxtest_getterandsetterreferencesremainhygienicunderlexicalshadowing_1() {
    check(
        "IdentifierSyntaxTest#getterAndSetterReferencesRemainHygienicUnderLexicalShadowing/1",
        "(import (rnrs) (rnrs mutable-pairs)) (let ((p (cons 4 5))) (let-syntax ((v (identifier-syntax (_ (car p)) ((set! _ e) (set-car! p e))))) (let ((p 100) (car #f) (set-car! #f)) (set! v 9) (list v p))))",
        "write",
        "(9 100)",
    );
}
#[test]
fn java_0638_identifiersyntaxtest_assignmentpatternsdestructuresyntaxandhandlerepeatedelements_1() {
    check(
        "IdentifierSyntaxTest#assignmentPatternsDestructureSyntaxAndHandleRepeatedElements/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define-syntax items (identifier-syntax (_ 'unused) ((set! _ (a ...)) (list a ...)))) (list (set! items (10 20 30)) (set! items ()))",
        "write",
        "((10 20 30) ())",
    );
}
#[test]
fn java_0639_identifiersyntaxtest_setterkeepsusesiteexpressionsandevaluatesthemonce_1() {
    check(
        "IdentifierSyntaxTest#setterKeepsUseSiteExpressionsAndEvaluatesThemOnce/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define p (cons 0 0)) (define count 0) (define-syntax v (identifier-syntax (_ (car p)) ((set! _ e) (let ((temporary e)) (set-car! p temporary))))) (let ((temporary 7)) (set! v (begin (set! count (+ count 1)) temporary))) (list v count)",
        "write",
        "(7 1)",
    );
}
#[test]
fn java_0640_identifiersyntaxtest_lexicalvariablesshadowbothidentifierandassignmentmacrouses_1() {
    check(
        "IdentifierSyntaxTest#lexicalVariablesShadowBothIdentifierAndAssignmentMacroUses/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define-syntax v (identifier-syntax 5)) (list (let ((v 10)) (set! v 20) v) v)",
        "write",
        "(20 5)",
    );
}
#[test]
fn java_0641_identifiersyntaxtest_renamedstandardkeywordskeeptheirbindingidentity_1() {
    check(
        "IdentifierSyntaxTest#renamedStandardKeywordsKeepTheirBindingIdentity/1",
        "(import (rename (rnrs) (identifier-syntax id-syntax) (set! assign!))) (define cell (vector 0)) (define-syntax v (id-syntax (_ (vector-ref cell 0)) ((assign! _ e) (vector-set! cell 0 e)))) (assign! v 9) v",
        "write",
        "9",
    );
}
#[test]
fn java_0642_identifiersyntaxtest_aliasesandrecursivelyboundidentifiertemplatescomposewithpatternmacros_1()
 {
    check(
        "IdentifierSyntaxTest#aliasesAndRecursivelyBoundIdentifierTemplatesComposeWithPatternMacros/1",
        "(import (rnrs) (rnrs mutable-pairs)) (letrec-syntax ((a (identifier-syntax b)) (b (identifier-syntax 42))) (let-syntax ((get (syntax-rules () ((_ ) a)))) (get)))",
        "write",
        "42",
    );
}
#[test]
fn java_0643_identifiersyntaxtest_aliasesandrecursivelyboundidentifiertemplatescomposewithpatternmacros_2()
 {
    check(
        "IdentifierSyntaxTest#aliasesAndRecursivelyBoundIdentifierTemplatesComposeWithPatternMacros/2",
        "(import (rnrs) (rnrs mutable-pairs)) (define-syntax loop (identifier-syntax loop)) loop",
        "error",
        "restriction",
    );
}
#[test]
fn java_0644_identifiersyntaxtest_exportedtemplatesretainprivatebindingsandworkthroughimportrenaming_1()
 {
    check(
        "IdentifierSyntaxTest#exportedTemplatesRetainPrivateBindingsAndWorkThroughImportRenaming/1",
        "(library (cell) (export view) (import (rnrs)) (define cell (vector 1)) (define-syntax view (identifier-syntax (_ (vector-ref cell 0)) ((set! _ e) (vector-set! cell 0 e)))))\n(import (rnrs) (rename (cell) (view v))) (set! v 12) (let ((cell #f) (vector-ref #f)) v)",
        "write",
        "12",
    );
}
#[test]
fn java_0645_identifiersyntaxtest_identifiertemplatespreservemultiplevaluesandtailcalls_2() {
    check(
        "IdentifierSyntaxTest#identifierTemplatesPreserveMultipleValuesAndTailCalls/2",
        "(import (rnrs) (rnrs mutable-pairs)) (define-syntax recur (identifier-syntax loop)) (define (loop n) (if (= n 0) n (recur (- n 1)))) (loop 100000)",
        "write",
        "0",
    );
}
#[test]
fn java_0646_identifiersyntaxtest_malformedclausespatternsandnonvariablesyntaxassignmentfailatcompiletime_1()
 {
    check(
        "IdentifierSyntaxTest#malformedClausesPatternsAndNonvariableSyntaxAssignmentFailAtCompileTime/1 [输入 1]",
        "(import (rnrs) (rnrs mutable-pairs)) (define-syntax v (identifier-syntax)) v",
        "error",
        "compile",
    );
    check(
        "IdentifierSyntaxTest#malformedClausesPatternsAndNonvariableSyntaxAssignmentFailAtCompileTime/1 [输入 2]",
        "(import (rnrs) (rnrs mutable-pairs)) (define-syntax v (identifier-syntax (1 2) ((set! _ e) e))) v",
        "error",
        "compile",
    );
    check(
        "IdentifierSyntaxTest#malformedClausesPatternsAndNonvariableSyntaxAssignmentFailAtCompileTime/1 [输入 3]",
        "(import (rnrs) (rnrs mutable-pairs)) (define-syntax v (identifier-syntax (_ 1) ((other _ e) e))) v",
        "error",
        "compile",
    );
    check(
        "IdentifierSyntaxTest#malformedClausesPatternsAndNonvariableSyntaxAssignmentFailAtCompileTime/1 [输入 4]",
        "(import (rnrs) (rnrs mutable-pairs)) (define-syntax v (identifier-syntax (_ 1) ((set! 1 e) e))) v",
        "error",
        "compile",
    );
    check(
        "IdentifierSyntaxTest#malformedClausesPatternsAndNonvariableSyntaxAssignmentFailAtCompileTime/1 [输入 5]",
        "(import (rnrs) (rnrs mutable-pairs)) (define-syntax v (identifier-syntax (_ 1) ((set! _ e extra) e))) v",
        "error",
        "compile",
    );
}
#[test]
fn java_0647_identifiersyntaxtest_malformedclausespatternsandnonvariablesyntaxassignmentfailatcompiletime_2()
 {
    check(
        "IdentifierSyntaxTest#malformedClausesPatternsAndNonvariableSyntaxAssignmentFailAtCompileTime/2",
        "(import (rnrs) (rnrs mutable-pairs)) (define-syntax v (identifier-syntax (_ 1) ((set! _ (a a)) a))) v",
        "error",
        "syntax",
    );
}
#[test]
fn java_0648_identifiersyntaxtest_malformedclausespatternsandnonvariablesyntaxassignmentfailatcompiletime_3()
 {
    check(
        "IdentifierSyntaxTest#malformedClausesPatternsAndNonvariableSyntaxAssignmentFailAtCompileTime/3",
        "(import (rnrs) (rnrs mutable-pairs)) (define-syntax v (syntax-rules () ((_ ) 1))) (set! v 2)",
        "error",
        "compile",
    );
}
#[test]
fn java_0649_identifiersyntaxtest_malformedclausespatternsandnonvariablesyntaxassignmentfailatcompiletime_4()
 {
    check(
        "IdentifierSyntaxTest#malformedClausesPatternsAndNonvariableSyntaxAssignmentFailAtCompileTime/4",
        "(import (rnrs) (rnrs mutable-pairs)) (define-syntax v (identifier-syntax (_ 1) ((set! _ (a b)) a))) (set! v 2)",
        "error",
        "syntax",
    );
}
#[test]
fn java_0650_implementationrestrictiontest_legalunsupportedconstructorlengthsraiseimplementationrestriction_1()
 {
    check(
        "ImplementationRestrictionTest#legalUnsupportedConstructorLengthsRaiseImplementationRestriction/1 [输入 1]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-vector 1048576) 'success)",
        "write",
        "restriction",
    );
    check(
        "ImplementationRestrictionTest#legalUnsupportedConstructorLengthsRaiseImplementationRestriction/1 [输入 2]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-string 1048576) 'success)",
        "write",
        "restriction",
    );
    check(
        "ImplementationRestrictionTest#legalUnsupportedConstructorLengthsRaiseImplementationRestriction/1 [输入 3]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-bytevector 1048576) 'success)",
        "write",
        "restriction",
    );
    check(
        "ImplementationRestrictionTest#legalUnsupportedConstructorLengthsRaiseImplementationRestriction/1 [输入 4]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-vector 1099511627776) 'success)",
        "write",
        "restriction",
    );
    check(
        "ImplementationRestrictionTest#legalUnsupportedConstructorLengthsRaiseImplementationRestriction/1 [输入 5]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-string 1099511627776) 'success)",
        "write",
        "restriction",
    );
    check(
        "ImplementationRestrictionTest#legalUnsupportedConstructorLengthsRaiseImplementationRestriction/1 [输入 6]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-bytevector 1099511627776) 'success)",
        "write",
        "restriction",
    );
    check(
        "ImplementationRestrictionTest#legalUnsupportedConstructorLengthsRaiseImplementationRestriction/1 [输入 7]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-vector (expt 2 4096)) 'success)",
        "write",
        "restriction",
    );
    check(
        "ImplementationRestrictionTest#legalUnsupportedConstructorLengthsRaiseImplementationRestriction/1 [输入 8]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-string (expt 2 4096)) 'success)",
        "write",
        "restriction",
    );
    check(
        "ImplementationRestrictionTest#legalUnsupportedConstructorLengthsRaiseImplementationRestriction/1 [输入 9]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-bytevector (expt 2 4096)) 'success)",
        "write",
        "restriction",
    );
}
#[test]
fn java_0651_implementationrestrictiontest_largestsupportedconstructorlengthsstillallocatecorrectly_1()
 {
    check(
        "ImplementationRestrictionTest#largestSupportedConstructorLengthsStillAllocateCorrectly/1",
        "(import (rnrs) (rnrs mutable-strings)) (vector-length (make-vector 1048575 42))",
        "write",
        "1048575",
    );
}
#[test]
fn java_0652_implementationrestrictiontest_largestsupportedconstructorlengthsstillallocatecorrectly_2()
 {
    check(
        "ImplementationRestrictionTest#largestSupportedConstructorLengthsStillAllocateCorrectly/2",
        "(import (rnrs) (rnrs mutable-strings)) (string-length (make-string 1048575 #\\x1F642))",
        "write",
        "1048575",
    );
}
#[test]
fn java_0653_implementationrestrictiontest_largestsupportedconstructorlengthsstillallocatecorrectly_3()
 {
    check(
        "ImplementationRestrictionTest#largestSupportedConstructorLengthsStillAllocateCorrectly/3",
        "(import (rnrs) (rnrs mutable-strings)) (bytevector-length (make-bytevector 1048575 255))",
        "write",
        "1048575",
    );
}
#[test]
fn java_0654_implementationrestrictiontest_legalunsupportedhashtablecapacitieshavethesamecondition_1()
 {
    check(
        "ImplementationRestrictionTest#legalUnsupportedHashtableCapacitiesHaveTheSameCondition/1 [输入 1]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-eq-hashtable 1048576) 'success)",
        "write",
        "restriction",
    );
    check(
        "ImplementationRestrictionTest#legalUnsupportedHashtableCapacitiesHaveTheSameCondition/1 [输入 2]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-eqv-hashtable 1099511627776) 'success)",
        "write",
        "restriction",
    );
    check(
        "ImplementationRestrictionTest#legalUnsupportedHashtableCapacitiesHaveTheSameCondition/1 [输入 3]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-hashtable symbol-hash eq? (expt 2 4096)) 'success)",
        "write",
        "restriction",
    );
    check(
        "ImplementationRestrictionTest#legalUnsupportedHashtableCapacitiesHaveTheSameCondition/1 [输入 4]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (hashtable-clear! (make-eq-hashtable) 1048576) 'success)",
        "write",
        "restriction",
    );
}
#[test]
fn java_0655_implementationrestrictiontest_legalunsupportedformattingprecisionisnotanassertion_1() {
    check(
        "ImplementationRestrictionTest#legalUnsupportedFormattingPrecisionIsNotAnAssertion/1 [输入 1]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (number->string 1.0 10 1048576) 'success)",
        "write",
        "restriction",
    );
    check(
        "ImplementationRestrictionTest#legalUnsupportedFormattingPrecisionIsNotAnAssertion/1 [输入 2]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (number->string 1.0 10 1099511627776) 'success)",
        "write",
        "restriction",
    );
    check(
        "ImplementationRestrictionTest#legalUnsupportedFormattingPrecisionIsNotAnAssertion/1 [输入 3]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (number->string 1.0 10 (expt 2 4096)) 'success)",
        "write",
        "restriction",
    );
}
#[test]
fn java_0656_implementationrestrictiontest_legalunsupportedformattingprecisionisnotanassertion_2() {
    check(
        "ImplementationRestrictionTest#legalUnsupportedFormattingPrecisionIsNotAnAssertion/2",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (number->string 1.0 10 1048575) 'success)",
        "write",
        "success",
    );
}
#[test]
fn java_0657_implementationrestrictiontest_invalidlengthcapacityandprecisiondomainsremainassertions_1()
 {
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 1]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-vector -1) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 2]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-string -1) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 3]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-bytevector -1) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 4]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-eq-hashtable -1) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 5]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-eqv-hashtable -1) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 6]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-vector -1099511627776) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 7]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-string -1099511627776) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 8]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-bytevector -1099511627776) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 9]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-eq-hashtable -1099511627776) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 10]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-eqv-hashtable -1099511627776) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 11]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-vector 1.0) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 12]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-string 1.0) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 13]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-bytevector 1.0) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 14]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-eq-hashtable 1.0) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 15]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-eqv-hashtable 1.0) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 16]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-vector 1/2) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 17]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-string 1/2) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 18]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-bytevector 1/2) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 19]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-eq-hashtable 1/2) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 20]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-eqv-hashtable 1/2) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 21]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-vector #f) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 22]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-string #f) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 23]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-bytevector #f) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 24]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-eq-hashtable #f) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 25]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-eqv-hashtable #f) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 26]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-vector '()) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 27]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-string '()) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 28]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-bytevector '()) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 29]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-eq-hashtable '()) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/1 [输入 30]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (make-eqv-hashtable '()) 'success)",
        "write",
        "assertion",
    );
}
#[test]
fn java_0658_implementationrestrictiontest_invalidlengthcapacityandprecisiondomainsremainassertions_2()
 {
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/2 [输入 1]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (number->string 1.0 10 -1) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/2 [输入 2]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (number->string 1.0 10 -1099511627776) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/2 [输入 3]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (number->string 1.0 10 1.0) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/2 [输入 4]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (number->string 1.0 10 1/2) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/2 [输入 5]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (number->string 1.0 10 #f) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/2 [输入 6]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (number->string 1.0 10 '()) 'success)",
        "write",
        "assertion",
    );
}
#[test]
fn java_0659_implementationrestrictiontest_invalidlengthcapacityandprecisiondomainsremainassertions_3()
 {
    check(
        "ImplementationRestrictionTest#invalidLengthCapacityAndPrecisionDomainsRemainAssertions/3",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (number->string 1.0 10 0) 'success)",
        "write",
        "assertion",
    );
}
#[test]
fn java_0660_implementationrestrictiontest_rejectedcapacitydoesnotclearthetableandtheinteractionremainsusable_1()
 {
    check(
        "ImplementationRestrictionTest#rejectedCapacityDoesNotClearTheTableAndTheInteractionRemainsUsable/1",
        "(import (rnrs) (rnrs mutable-strings)) (define h (make-eq-hashtable)) (hashtable-set! h 'key 42) (list (guard (c ((implementation-restriction-violation? c) 'restriction)) (hashtable-clear! h 1048576) 'wrong) (hashtable-size h) (hashtable-ref h 'key #f))",
        "write",
        "(restriction 1 42)",
    );
}
#[test]
fn java_0661_implementationrestrictiontest_storedobjectskeeptheirlocationsandimmutableobjectsrejectmutation_1()
 {
    check(
        "ImplementationRestrictionTest#storedObjectsKeepTheirLocationsAndImmutableObjectsRejectMutation/1",
        "(import (rnrs) (rnrs mutable-strings)) (define-record-type cell (fields (mutable item))) (let* ((item (list 42)) (p (cons item '())) (v (vector item)) (r (make-cell item)) (h (make-eq-hashtable))) (hashtable-set! h 'key item) (and (eqv? item (car p)) (eqv? item (vector-ref v 0)) (eqv? item (cell-item r)) (eqv? item (hashtable-ref h 'key #f))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0662_implementationrestrictiontest_storedobjectskeeptheirlocationsandimmutableobjectsrejectmutation_2()
 {
    check(
        "ImplementationRestrictionTest#storedObjectsKeepTheirLocationsAndImmutableObjectsRejectMutation/2 [输入 1]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (vector-set! '#(1) 0 42) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#storedObjectsKeepTheirLocationsAndImmutableObjectsRejectMutation/2 [输入 2]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (bytevector-u8-set! #vu8(1) 0 42) 'success)",
        "write",
        "assertion",
    );
    check(
        "ImplementationRestrictionTest#storedObjectsKeepTheirLocationsAndImmutableObjectsRejectMutation/2 [输入 3]",
        "(import (rnrs) (rnrs mutable-strings)) (guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) (string-set! (symbol->string 'x) 0 #\\y) 'success)",
        "write",
        "assertion",
    );
}
#[test]
fn java_0663_interactiontest_interactiveredefinitionandmixedtoplevelformsdonotrelaxfilebodies_5() {
    check(
        "InteractionTest#interactiveRedefinitionAndMixedTopLevelFormsDoNotRelaxFileBodies/5",
        "1 (define y 2) y",
        "error_any",
        "",
    );
}
#[test]
fn java_0664_intrinsiclimittest_atransformermayhandleitsownimplementationrestriction_1() {
    check(
        "IntrinsicLimitTest#aTransformerMayHandleItsOwnImplementationRestriction/1",
        "(import (for (rnrs) run expand)) (define-syntax answer (lambda (s) (guard (c ((implementation-restriction-violation? c) #'42)) (expt 2 65537) #'0))) (answer)",
        "write",
        "42",
    );
}
#[test]
fn java_0665_intrinsiclimittest_arejectedportcountdoesnotconsumetheinputandoutputremainsusable_1() {
    check(
        "IntrinsicLimitTest#aRejectedPortCountDoesNotConsumeTheInputAndOutputRemainsUsable/1",
        "(import (rnrs) (rnrs eval)) (define p (open-bytevector-input-port #vu8(65))) (let-values (((q extract) (open-bytevector-output-port))) (let ((result (guard (c ((implementation-restriction-violation? c) 'restriction) (else 'wrong)) (get-bytevector-n p (expt 2 100)) 'unexpected))) (put-u8 q 42) (list result (get-u8 p) (bytevector-u8-ref (extract) 0))))",
        "write",
        "(restriction 65 42)",
    );
}
#[test]
fn java_0666_intrinsiclimittest_restrictionunwindsdynamicwindbeforereturningtotheguard_1() {
    check(
        "IntrinsicLimitTest#restrictionUnwindsDynamicWindBeforeReturningToTheGuard/1",
        "(import (rnrs) (rnrs eval)) (define trace '()) (define result (guard (c ((implementation-restriction-violation? c) 'restriction) (else 'wrong)) (dynamic-wind (lambda () (set! trace (cons 'before trace))) (lambda () (expt 2 65537)) (lambda () (set! trace (cons 'after trace)))) 'unexpected)) (list result trace)",
        "write",
        "(restriction (after before))",
    );
}
#[test]
fn java_0667_intrinsiclimittest_cancellationremainsahostfailureevenwithalanguagehandler_3() {
    check(
        "IntrinsicLimitTest#cancellationRemainsAHostFailureEvenWithALanguageHandler/3",
        "(import (rnrs) (rnrs eval)) 42",
        "write",
        "42",
    );
}
#[test]
fn java_0668_languagefoundationtest_embeddingusestypedvaluesandrejectsforeignobjects_2() {
    check(
        "LanguageFoundationTest#embeddingUsesTypedValuesAndRejectsForeignObjects/2",
        "42",
        "write",
        "42",
    );
}
#[test]
fn java_0669_languagefoundationtest_dotteddatumsandr6rsbytevectorsroundtrip_1() {
    check(
        "LanguageFoundationTest#dottedDatumsAndR6rsBytevectorsRoundTrip/1",
        "'(a b . c)",
        "write",
        "(a b . c)",
    );
}
#[test]
fn java_0670_languagefoundationtest_dotteddatumsandr6rsbytevectorsroundtrip_2() {
    check(
        "LanguageFoundationTest#dottedDatumsAndR6rsBytevectorsRoundTrip/2",
        "'#(a (b . c))",
        "write",
        "#(a (b . c))",
    );
}
#[test]
fn java_0671_languagefoundationtest_dotteddatumsandr6rsbytevectorsroundtrip_3() {
    check(
        "LanguageFoundationTest#dottedDatumsAndR6rsBytevectorsRoundTrip/3",
        "#vu8(0 #xFF 16)",
        "write",
        "#vu8(0 255 16)",
    );
}
#[test]
fn java_0672_languagefoundationtest_dotteddatumsandr6rsbytevectorsroundtrip_4() {
    check(
        "LanguageFoundationTest#dottedDatumsAndR6rsBytevectorsRoundTrip/4",
        "'[1 2]",
        "write",
        "(1 2)",
    );
}
#[test]
fn java_0673_languagefoundationtest_dotteddatumsandr6rsbytevectorsroundtrip_5() {
    check(
        "LanguageFoundationTest#dottedDatumsAndR6rsBytevectorsRoundTrip/5",
        "[1 2)",
        "error",
        "reader",
    );
}
#[test]
fn java_0674_languagefoundationtest_dotteddatumsandr6rsbytevectorsroundtrip_6() {
    check(
        "LanguageFoundationTest#dottedDatumsAndR6rsBytevectorsRoundTrip/6",
        "#vu8(256)",
        "error",
        "reader",
    );
}
#[test]
fn java_0675_languagefoundationtest_dotteddatumsandr6rsbytevectorsroundtrip_7() {
    check(
        "LanguageFoundationTest#dottedDatumsAndR6rsBytevectorsRoundTrip/7",
        "(1 . 2)",
        "error",
        "compile",
    );
}
#[test]
fn java_0676_languagefoundationtest_unicodeescapescharactersandalllineendings_1() {
    check(
        "LanguageFoundationTest#unicodeEscapesCharactersAndAllLineEndings/1",
        "\"\\x41;\\x1f600;\"",
        "write",
        "\"A😀\"",
    );
}
#[test]
fn java_0677_languagefoundationtest_unicodeescapescharactersandalllineendings_2() {
    check(
        "LanguageFoundationTest#unicodeEscapesCharactersAndAllLineEndings/2",
        "#\\x1f600",
        "write",
        "#\\x1f600",
    );
}
#[test]
fn java_0678_languagefoundationtest_unicodeescapescharactersandalllineendings_3() {
    check(
        "LanguageFoundationTest#unicodeEscapesCharactersAndAllLineEndings/3",
        "#\\(",
        "write",
        "#\\x28",
    );
}
#[test]
fn java_0679_languagefoundationtest_unicodeescapescharactersandalllineendings_4() {
    check(
        "LanguageFoundationTest#unicodeEscapesCharactersAndAllLineEndings/4",
        "\"a\rb\r\ncd\"",
        "write",
        "\"a\\nb\\nc\\nd\"",
    );
}
#[test]
fn java_0680_languagefoundationtest_unicodeescapescharactersandalllineendings_5() {
    check(
        "LanguageFoundationTest#unicodeEscapesCharactersAndAllLineEndings/5",
        "\"a\\  \r\n  b\"",
        "write",
        "\"ab\"",
    );
}
#[test]
fn java_0681_languagefoundationtest_unicodeescapescharactersandalllineendings_6() {
    check(
        "LanguageFoundationTest#unicodeEscapesCharactersAndAllLineEndings/6",
        "'h\\x65;llo",
        "write",
        "hello",
    );
}
#[test]
fn java_0682_languagefoundationtest_unicodeescapescharactersandalllineendings_7() {
    check(
        "LanguageFoundationTest#unicodeEscapesCharactersAndAllLineEndings/7",
        "'\\x3bb;name",
        "write",
        "λname",
    );
}
#[test]
fn java_0683_languagefoundationtest_unicodeescapescharactersandalllineendings_8() {
    check(
        "LanguageFoundationTest#unicodeEscapesCharactersAndAllLineEndings/8 [输入 1]",
        "#\\xD800",
        "error",
        "reader",
    );
    check(
        "LanguageFoundationTest#unicodeEscapesCharactersAndAllLineEndings/8 [输入 2]",
        "#\\Alarm",
        "error",
        "reader",
    );
    check(
        "LanguageFoundationTest#unicodeEscapesCharactersAndAllLineEndings/8 [输入 3]",
        "\"\\x110000;\"",
        "error",
        "reader",
    );
    check(
        "LanguageFoundationTest#unicodeEscapesCharactersAndAllLineEndings/8 [输入 4]",
        "#\\(x",
        "error",
        "reader",
    );
}
#[test]
fn java_0684_languagefoundationtest_datumcommentsareboundedanddonotconsumefollowingforms_1() {
    check(
        "LanguageFoundationTest#datumCommentsAreBoundedAndDoNotConsumeFollowingForms/1",
        "#!r6rs #;(a . b) #; #; 0 1 42",
        "write",
        "42",
    );
}
#[test]
fn java_0685_languagefoundationtest_datumcommentsareboundedanddonotconsumefollowingforms_2() {
    check(
        "LanguageFoundationTest#datumCommentsAreBoundedAndDoNotConsumeFollowingForms/2",
        "#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;#;0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 ",
        "error",
        "restriction",
    );
}
#[test]
fn java_0686_languagefoundationtest_datumcommentsareboundedanddonotconsumefollowingforms_3() {
    check(
        "LanguageFoundationTest#datumCommentsAreBoundedAndDoNotConsumeFollowingForms/3",
        "#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#||#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#|#",
        "error",
        "restriction",
    );
}
#[test]
fn java_0687_languagefoundationtest_strictidentifiersrejectotherdialectsyntax_1() {
    check(
        "LanguageFoundationTest#strictIdentifiersRejectOtherDialectSyntax/1 [输入 1]",
        "|a b|",
        "error",
        "reader",
    );
    check(
        "LanguageFoundationTest#strictIdentifiersRejectOtherDialectSyntax/1 [输入 2]",
        "#u8(1)",
        "error",
        "reader",
    );
    check(
        "LanguageFoundationTest#strictIdentifiersRejectOtherDialectSyntax/1 [输入 3]",
        ".",
        "error",
        "reader",
    );
    check(
        "LanguageFoundationTest#strictIdentifiersRejectOtherDialectSyntax/1 [输入 4]",
        "1abc",
        "error",
        "reader",
    );
    check(
        "LanguageFoundationTest#strictIdentifiersRejectOtherDialectSyntax/1 [输入 5]",
        "@foo",
        "error",
        "reader",
    );
    check(
        "LanguageFoundationTest#strictIdentifiersRejectOtherDialectSyntax/1 [输入 6]",
        "#true",
        "error",
        "reader",
    );
    check(
        "LanguageFoundationTest#strictIdentifiersRejectOtherDialectSyntax/1 [输入 7]",
        "#0=(1)",
        "error",
        "reader",
    );
}
#[test]
fn java_0688_languagefoundationtest_strictidentifiersrejectotherdialectsyntax_2() {
    check(
        "LanguageFoundationTest#strictIdentifiersRejectOtherDialectSyntax/2",
        "'->result",
        "write",
        "->result",
    );
}
#[test]
fn java_0689_languagefoundationtest_strictidentifiersrejectotherdialectsyntax_3() {
    check(
        "LanguageFoundationTest#strictIdentifiersRejectOtherDialectSyntax/3",
        "#T",
        "write",
        "#t",
    );
}
#[test]
fn java_0690_languagefoundationtest_printednonlexicalsymbolnamesroundtripthroughinlineescapes_2() {
    check(
        "LanguageFoundationTest#printedNonLexicalSymbolNamesRoundTripThroughInlineEscapes/2",
        "+INF.0",
        "write",
        "+inf.0",
    );
}
#[test]
fn java_0691_languagefoundationtest_printednonlexicalsymbolnamesroundtripthroughinlineescapes_3() {
    check(
        "LanguageFoundationTest#printedNonLexicalSymbolNamesRoundTripThroughInlineEscapes/3",
        "+NAN.0",
        "write",
        "+nan.0",
    );
}
#[test]
fn java_0692_languagefoundationtest_fixedrestanddottedproceduredefinitions_1() {
    check(
        "LanguageFoundationTest#fixedRestAndDottedProcedureDefinitions/1",
        "((lambda args args) 1 2 3)",
        "write",
        "(1 2 3)",
    );
}
#[test]
fn java_0693_languagefoundationtest_fixedrestanddottedproceduredefinitions_2() {
    check(
        "LanguageFoundationTest#fixedRestAndDottedProcedureDefinitions/2",
        "((lambda (x . rest) rest) 1 2 3)",
        "write",
        "(2 3)",
    );
}
#[test]
fn java_0694_languagefoundationtest_fixedrestanddottedproceduredefinitions_3() {
    check(
        "LanguageFoundationTest#fixedRestAndDottedProcedureDefinitions/3",
        "(define (f x . rest) rest) (f 1)",
        "write",
        "()",
    );
}
#[test]
fn java_0695_languagefoundationtest_fixedrestanddottedproceduredefinitions_4() {
    check(
        "LanguageFoundationTest#fixedRestAndDottedProcedureDefinitions/4",
        "((lambda (a b . c) a) 1)",
        "error",
        "arity",
    );
}
#[test]
fn java_0696_languagefoundationtest_fixedrestanddottedproceduredefinitions_5() {
    check(
        "LanguageFoundationTest#fixedRestAndDottedProcedureDefinitions/5",
        "(lambda (x . x) x)",
        "error",
        "compile",
    );
}
#[test]
fn java_0697_languagefoundationtest_applyisatailtransferandchecksproperlists_1() {
    check(
        "LanguageFoundationTest#applyIsATailTransferAndChecksProperLists/1",
        "(apply + 1 2 '(3 4))",
        "write",
        "10",
    );
}
#[test]
fn java_0698_languagefoundationtest_applyisatailtransferandchecksproperlists_2() {
    check(
        "LanguageFoundationTest#applyIsATailTransferAndChecksProperLists/2",
        "(apply (lambda (x . rest) (+ x (car rest))) '(40 2))",
        "write",
        "42",
    );
}
#[test]
fn java_0699_languagefoundationtest_applyisatailtransferandchecksproperlists_3() {
    check(
        "LanguageFoundationTest#applyIsATailTransferAndChecksProperLists/3",
        "(define (f n) (if (= n 0) 0 (apply f (list (- n 1))))) (f 10000)",
        "write",
        "0",
    );
}
#[test]
fn java_0700_languagefoundationtest_applyisatailtransferandchecksproperlists_5() {
    check(
        "LanguageFoundationTest#applyIsATailTransferAndChecksProperLists/5",
        "(apply + '(1 . 2))",
        "error",
        "type",
    );
}
#[test]
fn java_0701_languagefoundationtest_multiplevaluesarenotsilentlycoercedtolists_1() {
    check(
        "LanguageFoundationTest#multipleValuesAreNotSilentlyCoercedToLists/1",
        "(values)",
        "value_count",
        "0",
    );
}
#[test]
fn java_0702_languagefoundationtest_multiplevaluesarenotsilentlycoercedtolists_2() {
    check(
        "LanguageFoundationTest#multipleValuesAreNotSilentlyCoercedToLists/2",
        "(values 1 2)",
        "value_count",
        "2",
    );
}
#[test]
fn java_0703_languagefoundationtest_multiplevaluesarenotsilentlycoercedtolists_3() {
    check(
        "LanguageFoundationTest#multipleValuesAreNotSilentlyCoercedToLists/3",
        "(call-with-values (lambda () (values 1 2)) +)",
        "write",
        "3",
    );
}
#[test]
fn java_0704_languagefoundationtest_multiplevaluesarenotsilentlycoercedtolists_4() {
    check(
        "LanguageFoundationTest#multipleValuesAreNotSilentlyCoercedToLists/4",
        "(call-with-values (lambda () (values 1 2)) (lambda args args))",
        "write",
        "(1 2)",
    );
}
#[test]
fn java_0705_languagefoundationtest_multiplevaluesarenotsilentlycoercedtolists_5() {
    check(
        "LanguageFoundationTest#multipleValuesAreNotSilentlyCoercedToLists/5",
        "(begin (values 1 2 3) 7)",
        "write",
        "7",
    );
}
#[test]
fn java_0706_languagefoundationtest_multiplevaluesarenotsilentlycoercedtolists_6() {
    check(
        "LanguageFoundationTest#multipleValuesAreNotSilentlyCoercedToLists/6",
        "(+ (values 1 2) 3)",
        "error",
        "values",
    );
}
#[test]
fn java_0707_languagefoundationtest_multiplevaluesarenotsilentlycoercedtolists_7() {
    check(
        "LanguageFoundationTest#multipleValuesAreNotSilentlyCoercedToLists/7",
        "(if (values) 1 2)",
        "error",
        "values",
    );
}
#[test]
fn java_0708_languagefoundationtest_multiplevaluesarenotsilentlycoercedtolists_8() {
    check(
        "LanguageFoundationTest#multipleValuesAreNotSilentlyCoercedToLists/8",
        "(call-with-values (lambda () (values 1 2)) (lambda (x) x))",
        "error",
        "arity",
    );
}
#[test]
fn java_0709_languagefoundationtest_continuationsescapeandrestorependingoperandstacks_1() {
    check(
        "LanguageFoundationTest#continuationsEscapeAndRestorePendingOperandStacks/1",
        "(call/cc (lambda (escape) (+ 1 (escape 99))))",
        "write",
        "99",
    );
}
#[test]
fn java_0710_languagefoundationtest_continuationsescapeandrestorependingoperandstacks_2() {
    check(
        "LanguageFoundationTest#continuationsEscapeAndRestorePendingOperandStacks/2",
        "(+ 1 (+ 2 (call/cc (lambda (k) (k 3)))))",
        "write",
        "6",
    );
}
#[test]
fn java_0711_languagefoundationtest_continuationsescapeandrestorependingoperandstacks_3() {
    check(
        "LanguageFoundationTest#continuationsEscapeAndRestorePendingOperandStacks/3",
        "(call-with-values (lambda () (call/cc (lambda (k) (k 4 5)))) list)",
        "write",
        "(4 5)",
    );
}
#[test]
fn java_0712_languagefoundationtest_continuationsaremultishotandpreservesharedcells_1() {
    check(
        "LanguageFoundationTest#continuationsAreMultiShotAndPreserveSharedCells/1",
        "(define saved #f) (define n 0) (define result (+ 10 (call/cc (lambda (k) (set! saved k) 1)))) (set! n (+ n 1)) (if (< n 3) (saved (+ n 1)) (list result n))",
        "write",
        "(13 3)",
    );
}
#[test]
fn java_0713_languagefoundationtest_pairshaveidentityandmutablealiasing_1() {
    check(
        "LanguageFoundationTest#pairsHaveIdentityAndMutableAliasing/1",
        "(define tail (list 2 3)) (define p (cons 1 tail)) (set-car! tail 9) (list (eq? (cdr p) tail) (eq? (list 1) (list 1)) (car (cdr p)))",
        "write",
        "(#t #f 9)",
    );
}
#[test]
fn java_0714_languagefoundationtest_pairshaveidentityandmutablealiasing_2() {
    check(
        "LanguageFoundationTest#pairsHaveIdentityAndMutableAliasing/2",
        "(equal? '(1 (2 . 3)) (list 1 (cons 2 3)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0715_languagefoundationtest_pairshaveidentityandmutablealiasing_3() {
    check(
        "LanguageFoundationTest#pairsHaveIdentityAndMutableAliasing/3",
        "(set-car! '(1 2) 3)",
        "error",
        "assertion",
    );
}
#[test]
fn java_0716_languagefoundationtest_cyclicequalityterminatesandwritersrejectunrepresentablecycles_1()
 {
    check(
        "LanguageFoundationTest#cyclicEqualityTerminatesAndWritersRejectUnrepresentableCycles/1",
        "(define a (cons 1 '())) (define b (cons 1 '())) (set-cdr! a a) (set-cdr! b b) (list (equal? a b) (list? a))",
        "write",
        "(#t #f)",
    );
}
#[test]
fn java_0717_languagefoundationtest_cyclicequalityterminatesandwritersrejectunrepresentablecycles_3()
 {
    check(
        "LanguageFoundationTest#cyclicEqualityTerminatesAndWritersRejectUnrepresentableCycles/3",
        "(define a (cons 1 '())) (set-cdr! a a) (length a)",
        "error",
        "type",
    );
}
#[test]
fn java_0718_languagefoundationtest_unicodestringindexesarescalarsandliteralsareimmutable_1() {
    check(
        "LanguageFoundationTest#unicodeStringIndexesAreScalarsAndLiteralsAreImmutable/1",
        "(define s (string-copy \"a😀b\")) (define before (string-ref s 1)) (string-set! s 1 #\\中) (list (string-length s) before s)",
        "write",
        "(3 #\\x1f600 \"a中b\")",
    );
}
#[test]
fn java_0719_languagefoundationtest_unicodestringindexesarescalarsandliteralsareimmutable_2() {
    check(
        "LanguageFoundationTest#unicodeStringIndexesAreScalarsAndLiteralsAreImmutable/2",
        "(string-set! \"abc\" 0 #\\x)",
        "error",
        "assertion",
    );
}
#[test]
fn java_0720_languagefoundationtest_unicodestringindexesarescalarsandliteralsareimmutable_3() {
    check(
        "LanguageFoundationTest#unicodeStringIndexesAreScalarsAndLiteralsAreImmutable/3",
        "(substring \"a😀b\" 1 3)",
        "write",
        "\"😀b\"",
    );
}
#[test]
fn java_0721_languagefoundationtest_unicodestringindexesarescalarsandliteralsareimmutable_4() {
    check(
        "LanguageFoundationTest#unicodeStringIndexesAreScalarsAndLiteralsAreImmutable/4",
        "(string<? \"\\xE000;\" \"😀\")",
        "write",
        "#t",
    );
}
#[test]
fn java_0722_languagefoundationtest_vectorandbytevectormutationsaretypedandbounded_1() {
    check(
        "LanguageFoundationTest#vectorAndBytevectorMutationsAreTypedAndBounded/1",
        "(define v (vector 1 2)) (vector-set! v 0 9) v",
        "write",
        "#(9 2)",
    );
}
#[test]
fn java_0723_languagefoundationtest_vectorandbytevectormutationsaretypedandbounded_2() {
    check(
        "LanguageFoundationTest#vectorAndBytevectorMutationsAreTypedAndBounded/2",
        "(define b (make-bytevector 2 0)) (bytevector-u8-set! b 1 255) b",
        "write",
        "#vu8(0 255)",
    );
}
#[test]
fn java_0724_languagefoundationtest_vectorandbytevectormutationsaretypedandbounded_3() {
    check(
        "LanguageFoundationTest#vectorAndBytevectorMutationsAreTypedAndBounded/3",
        "(vector-set! '#(1) 0 2)",
        "error",
        "assertion",
    );
}
#[test]
fn java_0725_languagefoundationtest_vectorandbytevectormutationsaretypedandbounded_4() {
    check(
        "LanguageFoundationTest#vectorAndBytevectorMutationsAreTypedAndBounded/4",
        "(bytevector-u8-set! #vu8(1) 0 2)",
        "error",
        "assertion",
    );
}
#[test]
fn java_0726_languagefoundationtest_vectorandbytevectormutationsaretypedandbounded_5() {
    check(
        "LanguageFoundationTest#vectorAndBytevectorMutationsAreTypedAndBounded/5",
        "(vector-ref (vector 1) 9)",
        "error",
        "range",
    );
}
#[test]
fn java_0727_languagefoundationtest_rationalarithmeticnormalizesandexactnessispreserved_1() {
    check(
        "LanguageFoundationTest#rationalArithmeticNormalizesAndExactnessIsPreserved/1",
        "(+ 1/3 1/6)",
        "write",
        "1/2",
    );
}
#[test]
fn java_0728_languagefoundationtest_rationalarithmeticnormalizesandexactnessispreserved_2() {
    check(
        "LanguageFoundationTest#rationalArithmeticNormalizesAndExactnessIsPreserved/2",
        "(/ 4 2)",
        "write",
        "2",
    );
}
#[test]
fn java_0729_languagefoundationtest_rationalarithmeticnormalizesandexactnessispreserved_3() {
    check(
        "LanguageFoundationTest#rationalArithmeticNormalizesAndExactnessIsPreserved/3",
        "(/ 1 -2)",
        "write",
        "-1/2",
    );
}
#[test]
fn java_0730_languagefoundationtest_rationalarithmeticnormalizesandexactnessispreserved_4() {
    check(
        "LanguageFoundationTest#rationalArithmeticNormalizesAndExactnessIsPreserved/4",
        "#e1.25",
        "write",
        "5/4",
    );
}
#[test]
fn java_0731_languagefoundationtest_rationalarithmeticnormalizesandexactnessispreserved_5() {
    check(
        "LanguageFoundationTest#rationalArithmeticNormalizesAndExactnessIsPreserved/5",
        "#e#xA",
        "write",
        "10",
    );
}
#[test]
fn java_0732_languagefoundationtest_rationalarithmeticnormalizesandexactnessispreserved_6() {
    check(
        "LanguageFoundationTest#rationalArithmeticNormalizesAndExactnessIsPreserved/6",
        "#x#eA",
        "write",
        "10",
    );
}
#[test]
fn java_0733_languagefoundationtest_rationalarithmeticnormalizesandexactnessispreserved_7() {
    check(
        "LanguageFoundationTest#rationalArithmeticNormalizesAndExactnessIsPreserved/7",
        "(list (exact? 1/2) (exact? #i1) (= 0.0 -0.0))",
        "write",
        "(#t #f #t)",
    );
}
#[test]
fn java_0734_languagefoundationtest_rationalarithmeticnormalizesandexactnessispreserved_8() {
    check(
        "LanguageFoundationTest#rationalArithmeticNormalizesAndExactnessIsPreserved/8",
        "(+ 1/2 1.0)",
        "write",
        "1.5",
    );
}
#[test]
fn java_0735_languagefoundationtest_rationalarithmeticnormalizesandexactnessispreserved_9() {
    check(
        "LanguageFoundationTest#rationalArithmeticNormalizesAndExactnessIsPreserved/9",
        "(/ 1 0)",
        "error",
        "numeric",
    );
}
#[test]
fn java_0736_languagefoundationtest_rationalarithmeticnormalizesandexactnessispreserved_10() {
    check(
        "LanguageFoundationTest#rationalArithmeticNormalizesAndExactnessIsPreserved/10",
        "#e1e9999999",
        "error",
        "restriction",
    );
}
#[test]
fn java_0737_lazypromisetest_delaydefersevaluationandmemoizesthevalueandobjectidentity_1() {
    check(
        "LazyPromiseTest#delayDefersEvaluationAndMemoizesTheValueAndObjectIdentity/1",
        "(import (rnrs) (rnrs r5rs)) (define count 0) (define p (delay (begin (set! count (+ count 1)) (list count)))) (list count (force p) (force p) count (eq? (force p) (force p)))",
        "write",
        "(0 (1) (1) 1 #t)",
    );
}
#[test]
fn java_0738_lazypromisetest_delaydefersevaluationandmemoizesthevalueandobjectidentity_2() {
    check(
        "LazyPromiseTest#delayDefersEvaluationAndMemoizesTheValueAndObjectIdentity/2",
        "(import (rnrs) (rnrs r5rs)) (delay (raise 'unforced))",
        "write",
        "#<promise>",
    );
}
#[test]
fn java_0739_lazypromisetest_delaydefersevaluationandmemoizesthevalueandobjectidentity_3() {
    check(
        "LazyPromiseTest#delayDefersEvaluationAndMemoizesTheValueAndObjectIdentity/3",
        "(import (rnrs) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (force (lambda () 1)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0740_lazypromisetest_recursiveforcingusesthefirstcompletedvalue_1() {
    check(
        "LazyPromiseTest#recursiveForcingUsesTheFirstCompletedValue/1",
        "(import (rnrs) (rnrs r5rs)) (define count 0) (define x 5) (define p (delay (begin (set! count (+ count 1)) (if (> count x) count (force p))))) (list (force p) (force p) count)",
        "write",
        "(6 6 6)",
    );
}
#[test]
fn java_0741_lazypromisetest_recursiveforcingusesthefirstcompletedvalue_2() {
    check(
        "LazyPromiseTest#recursiveForcingUsesTheFirstCompletedValue/2",
        "(import (rnrs) (rnrs r5rs)) (define count 0) (define p (delay (begin (set! count (+ count 1)) (if (= count 3) 5 (+ (force p) 1))))) (list (force p) (force p) count)",
        "write",
        "(5 5 3)",
    );
}
#[test]
fn java_0742_lazypromisetest_failuresdonotcacheavalueandcanberetried_1() {
    check(
        "LazyPromiseTest#failuresDoNotCacheAValueAndCanBeRetried/1",
        "(import (rnrs) (rnrs r5rs)) (define count 0) (define p (delay (begin (set! count (+ count 1)) (if (= count 1) (raise 'first) count)))) (list (guard (c (else 'failed)) (force p)) (force p) count)",
        "write",
        "(failed 2 2)",
    );
}
#[test]
fn java_0743_lazypromisetest_reenteringthethunkcontinuationcannotoverwritethememoizedvalue_1() {
    check(
        "LazyPromiseTest#reenteringTheThunkContinuationCannotOverwriteTheMemoizedValue/1",
        "(import (rnrs) (rnrs r5rs)) (define saved #f) (define phase 0) (define p (delay (call/cc (lambda (k) (set! saved k) 7)))) (let ((value (force p))) (if (= phase 0) (begin (set! phase 1) (saved 99)) (list value (force p))))",
        "write",
        "(7 7)",
    );
}
#[test]
fn java_0744_lazypromisetest_lazystreamsrunthroughtheexplicitvmandrespectbudgets_1() {
    check(
        "LazyPromiseTest#lazyStreamsRunThroughTheExplicitVmAndRespectBudgets/1",
        "(import (rnrs) (rnrs r5rs)) (define (stream n) (cons n (delay (stream (+ n 1))))) (let loop ((s (stream 0)) (n 1000)) (if (= n 0) (car s) (loop (force (cdr s)) (- n 1))))",
        "write",
        "1000",
    );
}
#[test]
fn java_0745_lazypromisetest_compatibilityarithmeticusestruncationanddivisorsignedmodulo_1() {
    check(
        "LazyPromiseTest#compatibilityArithmeticUsesTruncationAndDivisorSignedModulo/1",
        "(import (rnrs) (rnrs r5rs)) (list (quotient -13 4) (remainder -13 4) (modulo -13 5) (modulo 13 -5) (modulo -13 -4) (modulo -13.0 5) (exact->inexact 1) (inexact->exact 0.5))",
        "write",
        "(-3 -1 2 -2 -1 2.0 1.0 1/2)",
    );
}
#[test]
fn java_0746_lazypromisetest_compatibilityarithmeticusestruncationanddivisorsignedmodulo_2() {
    check(
        "LazyPromiseTest#compatibilityArithmeticUsesTruncationAndDivisorSignedModulo/2",
        "(import (rnrs) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (quotient 1 0))",
        "write",
        "#t",
    );
}
#[test]
fn java_0747_lazypromisetest_standardcompositedoesnotexportlazycompatibilitybindings_1() {
    check(
        "LazyPromiseTest#standardCompositeDoesNotExportLazyCompatibilityBindings/1",
        "(import (rnrs)) (force 1)",
        "error",
        "compile",
    );
}
#[test]
fn java_0748_lazypromisetest_standardcompositedoesnotexportlazycompatibilitybindings_2() {
    check(
        "LazyPromiseTest#standardCompositeDoesNotExportLazyCompatibilityBindings/2",
        "(import (rnrs)) (force 1)",
        "error_any",
        "",
    );
}
#[test]
fn java_0749_lazypromisetest_standardcompositedoesnotexportlazycompatibilitybindings_3() {
    check(
        "LazyPromiseTest#standardCompositeDoesNotExportLazyCompatibilityBindings/3",
        "(import (rnrs base) (prefix (rnrs r5rs) r:)) (r:force (r:delay (+ 1 2)))",
        "write",
        "3",
    );
}
#[test]
fn java_0750_libraryimportidentitytest_componentboundariesarepartoflibraryidentity_1() {
    check(
        "LibraryImportIdentityTest#componentBoundariesArePartOfLibraryIdentity/1",
        "(library (a b c) (export n) (import (rnrs)) (define n 0)) (library (a\\x20;b c) (export n) (import (rnrs)) (define n 1)) (library (a b\\x20;c) (export n) (import (rnrs)) (define n 2)) (library (a\\x20;b\\x20;c) (export n) (import (rnrs)) (define n 3)) (import (rnrs) (prefix (a b c) x:) (prefix (a\\x20;b c) y:) (prefix (a b\\x20;c) z:) (prefix (a\\x20;b\\x20;c) w:)) (list x:n y:n z:n w:n)",
        "write",
        "(0 1 2 3)",
    );
}
#[test]
fn java_0751_libraryimportidentitytest_escapedwhitespaceandunicodecomponentsremaindistinct_1() {
    check(
        "LibraryImportIdentityTest#escapedWhitespaceAndUnicodeComponentsRemainDistinct/1",
        "(library (a\\x20; b) (export n) (import (rnrs)) (define n 1)) (library (a \\x20;b) (export n) (import (rnrs)) (define n 2)) (library (a\\x20;\\x20;b) (export n) (import (rnrs)) (define n 3)) (library (测试 名称) (export n) (import (rnrs)) (define n 4)) (library (测试\\x20;名称) (export n) (import (rnrs)) (define n 5)) (import (rnrs) (prefix (a\\x20; b) a:) (prefix (a \\x20;b) b:) (prefix (a\\x20;\\x20;b) c:) (prefix (测试 名称) d:) (prefix (测试\\x20;名称) e:)) (list a:n b:n c:n d:n e:n)",
        "write",
        "(1 2 3 4 5)",
    );
}
#[test]
fn java_0752_libraryimportidentitytest_standardlibrarylookuprequirestheexactcomponentsequence_1() {
    check(
        "LibraryImportIdentityTest#standardLibraryLookupRequiresTheExactComponentSequence/1",
        "(library (rnrs\\x20;base) (export n) (import (rnrs)) (define n 42)) (import (rnrs) (rnrs\\x20;base)) (list n (+ 1 2))",
        "write",
        "(42 3)",
    );
}
#[test]
fn java_0753_libraryimportidentitytest_versionselectionisindependentforeachcomponentsequence_1() {
    check(
        "LibraryImportIdentityTest#versionSelectionIsIndependentForEachComponentSequence/1",
        "(library (a\\x20;b (1)) (export n) (import (rnrs)) (define n 11)) (library (a\\x20;b (2)) (export n) (import (rnrs)) (define n 12)) \n(library (a b (1)) (export n) (import (rnrs)) (define n 21)) (library (a b (2)) (export n) (import (rnrs)) (define n 22)) \n(import (rnrs) (prefix (a\\x20;b (1)) x:) (prefix (a b (2)) y:)) (list x:n y:n)",
        "write",
        "(11 22)",
    );
}
#[test]
fn java_0754_libraryimportidentitytest_onlyandexceptaresetoperationswithrepeatedsourcenames_1() {
    check(
        "LibraryImportIdentityTest#onlyAndExceptAreSetOperationsWithRepeatedSourceNames/1",
        "(import (rnrs) (prefix (only (rnrs base) + + +) a:) (prefix (except (only (rnrs base) + -) - - -) b:)) (list (a:+ 40 2) (eq? + a:+) (b:+ 21 21))",
        "write",
        "(42 #t 42)",
    );
}
#[test]
fn java_0755_libraryimportidentitytest_simultaneousrenamecansplitonesourceintotwodifferentaliases_1()
 {
    check(
        "LibraryImportIdentityTest#simultaneousRenameCanSplitOneSourceIntoTwoDifferentAliases/1",
        "(import (rnrs) (rename (only (rnrs base) +) (+ add) (+ sum))) (list (add 20 22) (sum 40 2) (eq? add sum))",
        "write",
        "(42 42 #t)",
    );
}
#[test]
fn java_0756_libraryimportidentitytest_simultaneousrenamecansplitonesourceintotwodifferentaliases_2()
 {
    check(
        "LibraryImportIdentityTest#simultaneousRenameCanSplitOneSourceIntoTwoDifferentAliases/2",
        "(import (rnrs) (rename (only (rnrs base) if) (if choose) (if branch))) (list (choose #t 1 (error #f \"wrong branch\")) (branch #f (error #f \"wrong branch\") 2))",
        "write",
        "(1 2)",
    );
}
#[test]
fn java_0757_libraryimportidentitytest_renamestillrejectsduplicatetargetsandintermediatenameconflicts_5()
 {
    check(
        "LibraryImportIdentityTest#renameStillRejectsDuplicateTargetsAndIntermediateNameConflicts/5",
        "(import (rename (only (rnrs base) + -) (+ -) (- +))) (+ 4 3)",
        "write",
        "1",
    );
}
#[test]
fn java_0758_libraryimportidentitytest_repeatedexportsofthesamebindingareidempotentandremainimmutable_1()
 {
    check(
        "LibraryImportIdentityTest#repeatedExportsOfTheSameBindingAreIdempotentAndRemainImmutable/1",
        "(library (repeat) (export n n (rename (n value) (n value))) (import (rnrs)) (define n (vector 42))) (import (rnrs) (repeat)) (list (vector-ref n 0) (eq? n value))",
        "write",
        "(42 #t)",
    );
}
#[test]
fn java_0759_libraryimportidentitytest_repeatedexportsofthesamebindingareidempotentandremainimmutable_2()
 {
    check(
        "LibraryImportIdentityTest#repeatedExportsOfTheSameBindingAreIdempotentAndRemainImmutable/2",
        "(library (repeat) (export n n) (import (rnrs)) (define n 42)) (import (rnrs) (repeat)) (set! n 1)",
        "error",
        "compile",
    );
}
#[test]
fn java_0760_libraryimportidentitytest_repeatedexportsofthesamebindingareidempotentandremainimmutable_3()
 {
    check(
        "LibraryImportIdentityTest#repeatedExportsOfTheSameBindingAreIdempotentAndRemainImmutable/3",
        "(library (repeat) (export n n) (import (rnrs)) (define n 42)) (import (rnrs) (repeat)) (set! n 1)",
        "error_any",
        "",
    );
}
#[test]
fn java_0761_libraryimportidentitytest_explicitevalandexportedmacrosusestructurallibraryidentity_1()
{
    check(
        "LibraryImportIdentityTest#explicitEvalAndExportedMacrosUseStructuralLibraryIdentity/1",
        "(library (a b) (export n) (import (rnrs)) (define n 11)) (library (a\\x20;b) (export result) (import (rnrs)) (define n 42) (define-syntax result (syntax-rules () ((_) n)))) (import (rnrs) (rnrs eval)) (let ((e (environment '(rnrs) '(a b) '(a\\x20;b)))) (list (eval 'n e) (eval '(result) e)))",
        "write",
        "(11 42)",
    );
}
#[test]
fn java_0762_libraryimportidentitytest_wrapperscontinuetodisambiguatelibrarieswhosenamesareimportsyntax_1()
 {
    check(
        "LibraryImportIdentityTest#wrappersContinueToDisambiguateLibrariesWhoseNamesAreImportSyntax/1",
        "(library (for) (export n) (import (rnrs)) (define n 1)) (library (library) (export n) (import (rnrs)) (define n 2)) (library (only) (export n) (import (rnrs)) (define n 3)) (library (except) (export n) (import (rnrs)) (define n 4)) (library (prefix) (export n) (import (rnrs)) (define n 5)) (library (rename) (export n) (import (rnrs)) (define n 6)) (import (rnrs) (prefix (library (for)) a:) (prefix (library (library)) b:) (prefix (library (only)) c:) (prefix (library (except)) d:) (prefix (library (prefix)) e:) (prefix (library (rename)) f:)) (list a:n b:n c:n d:n e:n f:n)",
        "write",
        "(1 2 3 4 5 6)",
    );
}
#[test]
fn java_0763_libraryinvocationtest_definitionrighthandsidesandbodyexpressionsrunlefttoright_1() {
    check(
        "LibraryInvocationTest#definitionRightHandSidesAndBodyExpressionsRunLeftToRight/1",
        "(library (order) (export result) (import (rnrs)) (define entries '()) (define (note x) (set! entries (append entries (list x))) x) (define a (note 'a)) (define b (note 'b)) (define (result) entries) (note 'body-1) (note 'body-2)) (import (rnrs) (order)) (result)",
        "write",
        "(a b body-1 body-2)",
    );
}
#[test]
fn java_0764_libraryinvocationtest_referenceddiamondlibrariesshareonerootinstanceandruneachrequiredbodyonce_1()
 {
    check(
        "LibraryInvocationTest#referencedDiamondLibrariesShareOneRootInstanceAndRunEachRequiredBodyOnce/1",
        "(library (root) (export cell bump!) (import (rnrs)) (define cell (vector 0)) (define (bump!) (vector-set! cell 0 (+ 1 (vector-ref cell 0))))) (library (left) (export cell left-ready) (import (rnrs) (root)) (define left-ready #t) (bump!)) (library (right) (export cell right-ready) (import (rnrs) (root)) (define right-ready #t) (bump!)) (library (top) (export cell left-ready right-ready) (import (left) (right))) (import (rnrs) (root) (prefix (top) t:)) (list (eq? cell t:cell) (vector-ref cell 0) t:left-ready t:right-ready)",
        "write",
        "(#t 2 #t #t)",
    );
}
#[test]
fn java_0765_libraryinvocationtest_dynamicallyinvokedlibraryinitializersusethecurrentcontinuablehandler_1()
 {
    check(
        "LibraryInvocationTest#dynamicallyInvokedLibraryInitializersUseTheCurrentContinuableHandler/1",
        "(library (need) (export value) (import (rnrs)) (define value (raise-continuable 'need))) (import (rnrs) (rnrs eval)) (with-exception-handler (lambda (x) (if (eq? x 'need) 42 (raise x))) (lambda () (eval 'value (environment '(need)))))",
        "write",
        "42",
    );
}
#[test]
fn java_0766_libraryinvocationtest_anescapedincompleteinitializercanresumeandbecomecomplete_1() {
    check(
        "LibraryInvocationTest#anEscapedIncompleteInitializerCanResumeAndBecomeComplete/1",
        "(library (shared) (export slots) (import (rnrs)) (define slots (vector #f #f))) (library (suspended) (export value) (import (rnrs) (shared)) (define value (call/cc (lambda (k) (vector-set! slots 1 k) ((vector-ref slots 0) 'escaped))))) (import (rnrs) (rnrs eval) (shared)) (let ((phase 0) (events '())) (let ((answer (call/cc (lambda (escape) (vector-set! slots 0 escape) (environment '(suspended)))))) (if (= phase 0) (begin (set! phase 1) (set! events (list answer (guard (c ((assertion-violation? c) 'incomplete)) (environment '(suspended))))) ((vector-ref slots 1) 42)) (list events (eval 'value answer) (eval 'value (environment '(suspended)))))))",
        "write",
        "((escaped incomplete) 42 42)",
    );
}
#[test]
fn java_0767_libraryinvocationtest_repeateddefinitioninitializationisrejectedwiththecapturedhandlerenvironment_1()
 {
    check(
        "LibraryInvocationTest#repeatedDefinitionInitializationIsRejectedWithTheCapturedHandlerEnvironment/1",
        "(library (saved) (export value resume) (import (rnrs)) (define slot (vector #f)) (define value (call/cc (lambda (k) (vector-set! slot 0 k) 42))) (define (resume x) ((vector-ref slot 0) x))) (import (rnrs) (rnrs eval)) (let ((attempts 0)) (call/cc (lambda (done) (with-exception-handler (lambda (c) (done (if (assertion-violation? c) 'rejected 'other))) (lambda () (let ((env (environment '(saved)))) (set! attempts (+ attempts 1)) (if (= attempts 1) ((eval 'resume env) 99) (done 'unchecked))))))))",
        "write",
        "rejected",
    );
}
#[test]
fn java_0768_libraryinvocationtest_initializervaluecountfailuredoesnotexposepartialexportsorpoisonotherlibraries_1()
 {
    check(
        "LibraryInvocationTest#initializerValueCountFailureDoesNotExposePartialExportsOrPoisonOtherLibraries/1",
        "(library (bad) (export first second) (import (rnrs)) (define first 1) (define second (values 2 3))) (library (good) (export value) (import (rnrs)) (define value 42)) (import (rnrs) (rnrs eval)) (list (guard (c ((assertion-violation? c) 'bad)) (environment '(bad))) (guard (c ((assertion-violation? c) 'incomplete)) (environment '(bad))) (eval 'value (environment '(good))))",
        "write",
        "(bad incomplete 42)",
    );
}
#[test]
fn java_0769_libraryinvocationtest_environmentaliasesandreexportsretainthesameruntimelocations_1() {
    check(
        "LibraryInvocationTest#environmentAliasesAndReexportsRetainTheSameRuntimeLocations/1",
        "(library (counter) (export next get) (import (rnrs)) (define n 0) (define (next) (set! n (+ n 1)) n) (define (get) n)) (library (relay) (export next get) (import (counter))) (import (rnrs) (rnrs eval)) (define a (environment '(rnrs) '(counter))) (define b (environment '(rnrs) '(prefix (relay) r:))) (let* ((one (eval '(next) a)) (two (eval '(r:next) b))) (list one two (eval '(get) a) (eq? (eval 'next a) (eval 'r:next b))))",
        "write",
        "(1 2 2 #t)",
    );
}
#[test]
fn java_0770_libraryinvocationtest_macrosintroduceprivatetransitiveruntimedependenciesfromexpandonlyimports_1()
 {
    check(
        "LibraryInvocationTest#macrosIntroducePrivateTransitiveRuntimeDependenciesFromExpandOnlyImports/1",
        "(library (private) (export value) (import (rnrs)) (define value 40)) (library (syntax maker) (export result) (import (rnrs) (private)) (define-syntax result (lambda (stx) #'(+ value 2)))) (import (rnrs) (rnrs eval) (for (syntax maker) expand)) (list (result) (eval '(result) (environment '(rnrs) '(for (syntax maker) expand))))",
        "write",
        "(42 42)",
    );
}
#[test]
fn java_0771_libraryinvocationtest_thirdphasetransformersuseexplicitpurehelpers_1() {
    check(
        "LibraryInvocationTest#thirdPhaseTransformersUseExplicitPureHelpers/1",
        "(library (helper) (export number) (import (rnrs)) (define (number) 42)) (import (rnrs) (for (helper) (meta 3))) (define-syntax outer (let-syntax ((middle (let-syntax ((inner (lambda (stx) (with-syntax ((n (datum->syntax #'inner (number)))) #'(lambda (stx) #'(lambda (stx) #'n)))))) (inner)))) (middle))) (outer)",
        "write",
        "42",
    );
}
#[test]
fn java_0772_libraryinvocationtest_negativereexportlevelsshiftbacktoanexpansionhelperreference_1() {
    check(
        "LibraryInvocationTest#negativeReexportLevelsShiftBackToAnExpansionHelperReference/1",
        "(library (introducer) (export make) (import (except (rnrs) +) (for (only (rnrs) +) (meta -1))) (define (make stx) (syntax-case stx () ((_ x) #'(+ x 2))))) (library (relay) (export make) (import (for (introducer) (meta -1)))) (import (rnrs) (for (relay) (meta 2))) (define-syntax result make) (result 40)",
        "write",
        "42",
    );
}
#[test]
fn java_0773_libraryinvocationtest_versionintegersareunboundedandemptyversionsshareoneidentity_1() {
    check(
        "LibraryInvocationTest#versionIntegersAreUnboundedAndEmptyVersionsShareOneIdentity/1",
        "(library (contract huge (999999999999999999999999999999 2)) (export value) (import (rnrs)) (define value 42)) (import (rnrs) (rnrs eval)) (list (eval 'value (environment '(contract huge ((>= 999999999999999999999999999998) 2)))) (guard (c (else 'absent)) (environment '(contract huge ((<= 999999999999999999999999999998))))) (eval 'value (environment '(contract huge ((not (<= 999999999999999999999999999998)))))))",
        "write",
        "(42 absent 42)",
    );
}
#[test]
fn java_0774_libraryinvocationtest_versionintegersareunboundedandemptyversionsshareoneidentity_2() {
    check(
        "LibraryInvocationTest#versionIntegersAreUnboundedAndEmptyVersionsShareOneIdentity/2",
        "(library (contract empty) (export value) (import (rnrs)) (define value (vector 42))) (import (rnrs) (rnrs eval)) (eq? (eval 'value (environment '(contract empty))) (eval 'value (environment '(contract empty ()))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0775_libraryinvocationtest_versionintegersareunboundedandemptyversionsshareoneidentity_3() {
    check(
        "LibraryInvocationTest#versionIntegersAreUnboundedAndEmptyVersionsShareOneIdentity/3",
        "(library (same) (export) (import)) (library (same ()) (export) (import)) (import) 1",
        "error_any",
        "",
    );
}
#[test]
fn java_0776_libraryinvocationtest_versionintegersareunboundedandemptyversionsshareoneidentity_4() {
    check(
        "LibraryInvocationTest#versionIntegersAreUnboundedAndEmptyVersionsShareOneIdentity/4",
        "(library (same) (export) (import)) (library (same ()) (export) (import)) (import) 1",
        "error",
        "library",
    );
}
#[test]
fn java_0777_libraryinvocationtest_invalidversionconstraintsarerejectedeveninbranchesthatcannotmatch_1()
 {
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/1 [输入 1]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version (-1))) n",
        "error_any",
        "",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/1 [输入 2]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version (1.0))) n",
        "error_any",
        "",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/1 [输入 3]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version (1/2))) n",
        "error_any",
        "",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/1 [输入 4]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version ((>=)))) n",
        "error_any",
        "",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/1 [输入 5]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version ((<= 1 2)))) n",
        "error_any",
        "",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/1 [输入 6]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version ((not)))) n",
        "error_any",
        "",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/1 [输入 7]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version ((not 1 2)))) n",
        "error_any",
        "",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/1 [输入 8]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version ((unknown 1)))) n",
        "error_any",
        "",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/1 [输入 9]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version (not))) n",
        "error_any",
        "",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/1 [输入 10]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version (not () ()))) n",
        "error_any",
        "",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/1 [输入 11]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version (and (9) ((unknown 1))))) n",
        "error_any",
        "",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/1 [输入 12]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version (or () ((>= -1))))) n",
        "error_any",
        "",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/1 [输入 13]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version ((and 9 (>= -1))))) n",
        "error_any",
        "",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/1 [输入 14]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version (and () (not (1.0))))) n",
        "error_any",
        "",
    );
}
#[test]
fn java_0778_libraryinvocationtest_invalidversionconstraintsarerejectedeveninbranchesthatcannotmatch_2()
 {
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/2 [输入 1]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version (-1))) n",
        "error",
        "library",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/2 [输入 2]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version (1.0))) n",
        "error",
        "library",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/2 [输入 3]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version (1/2))) n",
        "error",
        "library",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/2 [输入 4]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version ((>=)))) n",
        "error",
        "library",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/2 [输入 5]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version ((<= 1 2)))) n",
        "error",
        "library",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/2 [输入 6]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version ((not)))) n",
        "error",
        "library",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/2 [输入 7]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version ((not 1 2)))) n",
        "error",
        "library",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/2 [输入 8]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version ((unknown 1)))) n",
        "error",
        "library",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/2 [输入 9]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version (not))) n",
        "error",
        "library",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/2 [输入 10]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version (not () ()))) n",
        "error",
        "library",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/2 [输入 11]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version (and (9) ((unknown 1))))) n",
        "error",
        "library",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/2 [输入 12]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version (or () ((>= -1))))) n",
        "error",
        "library",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/2 [输入 13]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version ((and 9 (>= -1))))) n",
        "error",
        "library",
    );
    check(
        "LibraryInvocationTest#invalidVersionConstraintsAreRejectedEvenInBranchesThatCannotMatch/2 [输入 14]",
        "(library (contract version (1 2 3)) (export n) (import (rnrs)) (define n 42)) (import (contract version (and () (not (1.0))))) n",
        "error",
        "library",
    );
}
#[test]
fn java_0779_libraryinvocationtest_afailedlibraryvisitcanberetriedfordiagnosticswithoutpoisoningothervisits_1()
 {
    check(
        "LibraryInvocationTest#aFailedLibraryVisitCanBeRetriedForDiagnosticsWithoutPoisoningOtherVisits/1",
        "(library (bad) (export missing) (import (rnrs)) (define-syntax x (syntax-rules () ((_) 1))))\n(library (good) (export value) (import (rnrs)) (define value 42))\n(import (rnrs) (rnrs eval)) (let* ((a (guard (c (else 'bad)) (environment '(bad)))) (b (guard (c (else 'bad)) (environment '(bad))))) (list a b (eval 'value (environment '(good)))))",
        "write",
        "(bad bad 42)",
    );
}
#[test]
fn java_0780_libraryphasetest_separatetransformerinitializationsandapplicationsshareonehelperinstance_1()
 {
    check(
        "LibraryPhaseTest#separateTransformerInitializationsAndApplicationsShareOneHelperInstance/1",
        "(library (counter) (export next get) (import (rnrs)) (define n 0) (define (next) (set! n (+ n 1)) n) (define (get) n)) (import (rnrs) (for (counter) expand)) (define-syntax a (let ((initial (next))) (lambda (stx) (datum->syntax #'a (if (identifier? stx) initial (next)))))) (define-syntax b (let ((initial (next))) (lambda (stx) (datum->syntax #'b (if (identifier? stx) initial (next)))))) (list a b (a) (b))",
        "write",
        "(1 2 3 4)",
    );
}
#[test]
fn java_0781_libraryphasetest_runtimeandexpansionhaveseparatecellsandbothreusealiases_1() {
    check(
        "LibraryPhaseTest#runtimeAndExpansionHaveSeparateCellsAndBothReuseAliases/1",
        "(library (counter) (export next get) (import (rnrs)) (define n 0) (define (next) (set! n (+ n 1)) n) (define (get) n)) (import (rnrs) (for (counter) run expand) (prefix (counter) c:)) (define-syntax initial (let ((n (next))) (lambda (stx) (datum->syntax #'initial n)))) (list (initial) (next) (c:next) (get))",
        "write",
        "(1 1 2 2)",
    );
}
#[test]
fn java_0782_libraryphasetest_nestedtransformerrhscanusemetatwoimports_1() {
    check(
        "LibraryPhaseTest#nestedTransformerRhsCanUseMetaTwoImports/1",
        "(library (helper) (export result) (import (rnrs)) (define (result) 42)) (import (rnrs) (for (helper) (meta 2))) (define-syntax outer (let-syntax ((inner (lambda (stx) (with-syntax ((n (datum->syntax #'inner (result)))) #'(lambda (input) #'n))))) (inner))) (outer)",
        "write",
        "42",
    );
}
#[test]
fn java_0783_libraryphasetest_negativelevelscansupplyidentifiersintroducedbyexpansionhelpers_1() {
    check(
        "LibraryPhaseTest#negativeLevelsCanSupplyIdentifiersIntroducedByExpansionHelpers/1",
        "(library (introducer) (export make-add) (import (except (rnrs base) +) (for (only (rnrs base) +) (meta -1)) (rnrs syntax-case)) (define (make-add stx) (syntax-case stx () ((_ n) #'(+ n 2))))) (import (rnrs) (for (introducer) expand)) (define-syntax add-two make-add) (add-two 40)",
        "write",
        "42",
    );
}
#[test]
fn java_0784_libraryphasetest_expansionclosureskeepprivatelibraryvariablesandcontroloperators_1() {
    check(
        "LibraryPhaseTest#expansionClosuresKeepPrivateLibraryVariablesAndControlOperators/1",
        "(library (helper) (export compute) (import (rnrs)) (define hidden 40) (define (compute) (call/cc (lambda (return) (return (+ hidden 2)))))) (import (rnrs) (for (helper) expand)) (define-syntax result (lambda (stx) (datum->syntax #'result (compute)))) (result)",
        "write",
        "42",
    );
}
#[test]
fn java_0785_libraryphasetest_phasesyntaxrejectsinexactandmalformedlevels_1() {
    check(
        "LibraryPhaseTest#phaseSyntaxRejectsInexactAndMalformedLevels/1 [输入 1]",
        "(import (for (rnrs) (meta 1.0))) 1",
        "error_any",
        "",
    );
    check(
        "LibraryPhaseTest#phaseSyntaxRejectsInexactAndMalformedLevels/1 [输入 2]",
        "(import (for (rnrs) (meta 1/2))) 1",
        "error_any",
        "",
    );
    check(
        "LibraryPhaseTest#phaseSyntaxRejectsInexactAndMalformedLevels/1 [输入 3]",
        "(import (for (rnrs) (meta))) 1",
        "error_any",
        "",
    );
    check(
        "LibraryPhaseTest#phaseSyntaxRejectsInexactAndMalformedLevels/1 [输入 4]",
        "(import (for (rnrs) (meta 1 2))) 1",
        "error_any",
        "",
    );
    check(
        "LibraryPhaseTest#phaseSyntaxRejectsInexactAndMalformedLevels/1 [输入 5]",
        "(import (for (rnrs) unknown)) 1",
        "error_any",
        "",
    );
    check(
        "LibraryPhaseTest#phaseSyntaxRejectsInexactAndMalformedLevels/1 [输入 6]",
        "(import (for)) 1",
        "error_any",
        "",
    );
}
#[test]
fn java_0786_libraryphasetest_phasesyntaxrejectsinexactandmalformedlevels_2() {
    check(
        "LibraryPhaseTest#phaseSyntaxRejectsInexactAndMalformedLevels/2 [输入 1]",
        "(import (for (rnrs) (meta 1.0))) 1",
        "error",
        "library",
    );
    check(
        "LibraryPhaseTest#phaseSyntaxRejectsInexactAndMalformedLevels/2 [输入 2]",
        "(import (for (rnrs) (meta 1/2))) 1",
        "error",
        "library",
    );
    check(
        "LibraryPhaseTest#phaseSyntaxRejectsInexactAndMalformedLevels/2 [输入 3]",
        "(import (for (rnrs) (meta))) 1",
        "error",
        "library",
    );
    check(
        "LibraryPhaseTest#phaseSyntaxRejectsInexactAndMalformedLevels/2 [输入 4]",
        "(import (for (rnrs) (meta 1 2))) 1",
        "error",
        "library",
    );
    check(
        "LibraryPhaseTest#phaseSyntaxRejectsInexactAndMalformedLevels/2 [输入 5]",
        "(import (for (rnrs) unknown)) 1",
        "error",
        "library",
    );
    check(
        "LibraryPhaseTest#phaseSyntaxRejectsInexactAndMalformedLevels/2 [输入 6]",
        "(import (for)) 1",
        "error",
        "library",
    );
}
#[test]
fn java_0787_libraryphasetest_zeroimportlevelsarevalidandhaveanemptyeffectivelevelset_2() {
    check(
        "LibraryPhaseTest#zeroImportLevelsAreValidAndHaveAnEmptyEffectiveLevelSet/2",
        "(import (for (rnrs))) 1",
        "write",
        "1",
    );
}
#[test]
fn java_0788_libraryphasetest_officialmvletandletdivexamplesusetheexpansionhelperlibrary_1() {
    check(
        "LibraryPhaseTest#officialMvletAndLetDivExamplesUseTheExpansionHelperLibrary/1",
        "(library (my-helpers id-stuff) (export find-dup) (import (rnrs)) (define (find-dup l) (and (pair? l) (let loop ((rest (cdr l))) (cond ((null? rest) (find-dup (cdr l))) ((bound-identifier=? (car l) (car rest)) (car rest)) (else (loop (cdr rest)))))))) (library (my-helpers values-stuff) (export mvlet) (import (rnrs) (for (my-helpers id-stuff) expand)) (define-syntax mvlet (lambda (stx) (syntax-case stx () ((_ ((id ...) expr) body0 body ...) (not (find-dup #'(id ...))) #'(call-with-values (lambda () expr) (lambda (id ...) body0 body ...))))))) (library (let-div) (export let-div) (import (rnrs) (my-helpers values-stuff) (rnrs r5rs)) (define (quotient+remainder n d) (let ((q (quotient n d))) (values q (- n (* q d))))) (define-syntax let-div (syntax-rules () ((_ n d (q r) body0 body ...) (mvlet ((q r) (quotient+remainder n d)) body0 body ...))))) (import (rnrs) (let-div)) (let-div 17 5 (q r) (list q r))",
        "write",
        "(3 2)",
    );
}
#[test]
fn java_0789_libraryphasetest_dynamicevaluationinitializeslibraryreferencesintroducedbyanexpandonlymacro_1()
 {
    check(
        "LibraryPhaseTest#dynamicEvaluationInitializesLibraryReferencesIntroducedByAnExpandOnlyMacro/1",
        "(library (helper) (export answer) (import (rnrs)) (define secret 42) (define-syntax answer (lambda (stx) #'secret)))\n(import (rnrs) (rnrs eval)) (define e (environment '(rnrs) '(for (helper) expand))) (list (eval '(answer) e) (eval '(answer) e))",
        "write",
        "(42 42)",
    );
}
#[test]
fn java_0790_libraryphasetest_independentevaluationshaveindependentexpansionlibrarystate_1() {
    check(
        "LibraryPhaseTest#independentEvaluationsHaveIndependentExpansionLibraryState/1",
        "(library (counter) (export next get) (import (rnrs)) (define n 0) (define (next) (set! n (+ n 1)) n) (define (get) n)) (import (rnrs) (for (counter) expand)) (define-syntax initial (lambda (stx) (datum->syntax #'initial (next)))) (initial)",
        "write",
        "1",
    );
}
#[test]
fn java_0791_libraryphasetest_independentevaluationshaveindependentexpansionlibrarystate_2() {
    check(
        "LibraryPhaseTest#independentEvaluationsHaveIndependentExpansionLibraryState/2",
        "(library (counter) (export next get) (import (rnrs)) (define n 0) (define (next) (set! n (+ n 1)) n) (define (get) n)) (import (rnrs) (for (counter) expand)) (define-syntax initial (lambda (stx) (datum->syntax #'initial (next)))) (initial)",
        "write",
        "1",
    );
}
#[test]
fn java_0792_libraryphasetest_nestedevalduringexpansionresolvesexplicitlibrarysources_1() {
    check(
        "LibraryPhaseTest#nestedEvalDuringExpansionResolvesExplicitLibrarySources/1",
        "(library (helper) (export n) (import (rnrs)) (define n 42)) (import (rnrs) (for (rnrs eval) expand)) (define-syntax answer (let ((e (environment '(helper)))) (lambda (stx) (datum->syntax #'answer (eval 'n e))))) (answer)",
        "write",
        "42",
    );
}
#[test]
fn java_0793_librarytest_standardlibrarieshaverealexportboundaries_1() {
    check(
        "LibraryTest#standardLibrariesHaveRealExportBoundaries/1",
        "(import (rnrs base (6))) (+ 1 2)",
        "write",
        "3",
    );
}
#[test]
fn java_0794_librarytest_standardlibrarieshaverealexportboundaries_2() {
    check(
        "LibraryTest#standardLibrariesHaveRealExportBoundaries/2",
        "(import (rnrs (6))) (filter even? '(1 2 3 4))",
        "write",
        "(2 4)",
    );
}
#[test]
fn java_0795_librarytest_standardlibrarieshaverealexportboundaries_3() {
    check(
        "LibraryTest#standardLibrariesHaveRealExportBoundaries/3",
        "(import (rnrs (6))) (set-car! (cons 1 2) 3)",
        "error",
        "compile",
    );
}
#[test]
fn java_0796_librarytest_standardlibrarieshaverealexportboundaries_4() {
    check(
        "LibraryTest#standardLibrariesHaveRealExportBoundaries/4",
        "(import (rnrs base (6))) (display 1)",
        "error",
        "compile",
    );
}
#[test]
fn java_0797_librarytest_standardlibrarieshaverealexportboundaries_5() {
    check(
        "LibraryTest#standardLibrariesHaveRealExportBoundaries/5",
        "(import (rnrs base (6))) (filter even? '(1 2))",
        "error",
        "compile",
    );
}
#[test]
fn java_0798_librarytest_standardlibrarieshaverealexportboundaries_6() {
    check(
        "LibraryTest#standardLibrariesHaveRealExportBoundaries/6",
        "(import (rnrs base) (rnrs mutable-pairs)) (define p (cons 1 3)) (set-car! p 2) p",
        "write",
        "(2 . 3)",
    );
}
#[test]
fn java_0799_librarytest_standardlibrarieshaverealexportboundaries_7() {
    check(
        "LibraryTest#standardLibrariesHaveRealExportBoundaries/7",
        "(import (rnrs base)) (rationalize 1/3 1/10)",
        "write",
        "1/3",
    );
}
#[test]
fn java_0800_librarytest_standardlibrarieshaverealexportboundaries_8() {
    check(
        "LibraryTest#standardLibrariesHaveRealExportBoundaries/8",
        "(import (rnrs io ports)) (binary-port? (standard-input-port))",
        "write",
        "#t",
    );
}
#[test]
fn java_0801_librarytest_standardlibrarieshaverealexportboundaries_10() {
    check(
        "LibraryTest#standardLibrariesHaveRealExportBoundaries/10",
        "(import (only (rnrs base) nonexistent)) 1",
        "error",
        "library",
    );
}
#[test]
fn java_0802_librarytest_importtransformationscomposeandpreserveidentity_1() {
    check(
        "LibraryTest#importTransformationsComposeAndPreserveIdentity/1",
        "(import (prefix (only (rnrs base) +) math:)) (math:+ 1 2)",
        "write",
        "3",
    );
}
#[test]
fn java_0803_librarytest_importtransformationscomposeandpreserveidentity_2() {
    check(
        "LibraryTest#importTransformationsComposeAndPreserveIdentity/2",
        "(import (rename (only (rnrs base) +) (+ sum))) (sum 1 2)",
        "write",
        "3",
    );
}
#[test]
fn java_0804_librarytest_importtransformationscomposeandpreserveidentity_3() {
    check(
        "LibraryTest#importTransformationsComposeAndPreserveIdentity/3",
        "(import (rename (only (rnrs base) + -) (+ -) (- +))) (+ 4 3)",
        "write",
        "1",
    );
}
#[test]
fn java_0805_librarytest_importtransformationscomposeandpreserveidentity_4() {
    check(
        "LibraryTest#importTransformationsComposeAndPreserveIdentity/4",
        "(import (prefix (except (only (rnrs base) + -) -) p:)) (p:+ 1 2)",
        "write",
        "3",
    );
}
#[test]
fn java_0806_librarytest_importtransformationscomposeandpreserveidentity_5() {
    check(
        "LibraryTest#importTransformationsComposeAndPreserveIdentity/5",
        "(import (rnrs base) (prefix (only (rnrs base) +) x:)) (eq? + x:+)",
        "write",
        "#t",
    );
}
#[test]
fn java_0807_librarytest_importtransformationscomposeandpreserveidentity_6() {
    check(
        "LibraryTest#importTransformationsComposeAndPreserveIdentity/6",
        "(import (rename (only (rnrs base) if) (if choose))) (choose #t 3 4)",
        "write",
        "3",
    );
}
#[test]
fn java_0808_librarytest_importtransformationscomposeandpreserveidentity_7() {
    check(
        "LibraryTest#importTransformationsComposeAndPreserveIdentity/7",
        "(import (rename (rnrs base) (+ -))) 1",
        "error",
        "library",
    );
}
#[test]
fn java_0809_librarytest_importtransformationscomposeandpreserveidentity_8() {
    check(
        "LibraryTest#importTransformationsComposeAndPreserveIdentity/8",
        "(import (only (rnrs base) + +)) (+ 1 2)",
        "write",
        "3",
    );
}
#[test]
fn java_0810_librarytest_importtransformationscomposeandpreserveidentity_9() {
    check(
        "LibraryTest#importTransformationsComposeAndPreserveIdentity/9",
        "(import (except (rnrs base) missing)) 1",
        "error",
        "library",
    );
}
#[test]
fn java_0811_librarytest_importtransformationscomposeandpreserveidentity_10() {
    check(
        "LibraryTest#importTransformationsComposeAndPreserveIdentity/10",
        "(import (only (rnrs base) +)) (if #t 1 2)",
        "error",
        "compile",
    );
}
#[test]
fn java_0812_librarytest_importedbindingsarereadonlybutmutableobjectscanbechanged_1() {
    check(
        "LibraryTest#importedBindingsAreReadOnlyButMutableObjectsCanBeChanged/1",
        "(import (rnrs base)) (set! + (lambda (x) x))",
        "error",
        "compile",
    );
}
#[test]
fn java_0813_librarytest_importedbindingsarereadonlybutmutableobjectscanbechanged_2() {
    check(
        "LibraryTest#importedBindingsAreReadOnlyButMutableObjectsCanBeChanged/2",
        "(import (rnrs base)) (define + 3) +",
        "error",
        "compile",
    );
}
#[test]
fn java_0814_librarytest_importedbindingsarereadonlybutmutableobjectscanbechanged_3() {
    check(
        "LibraryTest#importedBindingsAreReadOnlyButMutableObjectsCanBeChanged/3",
        "(import (rnrs base)) (define-syntax + (syntax-rules () ((_ x) x)))",
        "error",
        "compile",
    );
}
#[test]
fn java_0815_librarytest_importedbindingsarereadonlybutmutableobjectscanbechanged_4() {
    check(
        "LibraryTest#importedBindingsAreReadOnlyButMutableObjectsCanBeChanged/4",
        "(import (rnrs base)) (define n 1) (set! n 3) n",
        "write",
        "3",
    );
}
#[test]
fn java_0816_librarytest_importedbindingsarereadonlybutmutableobjectscanbechanged_5() {
    check(
        "LibraryTest#importedBindingsAreReadOnlyButMutableObjectsCanBeChanged/5",
        "(library (objects) (export item) (import (rnrs base)) (define item (vector 1))) (import (rnrs base) (objects)) (vector-set! item 0 3) item",
        "write",
        "#(3)",
    );
}
#[test]
fn java_0817_librarytest_aliasesandreexportsshareonelibraryinstance_1() {
    check(
        "LibraryTest#aliasesAndReexportsShareOneLibraryInstance/1",
        "(library (demo counter (1 2)) (export next get (rename (get alias))) (import (rnrs base (6))) (define n 0) (define (get) n) (define (next) (set! n (+ n 1)) n))\n(library (relay) (export next get) (import (demo counter)))\n(import (rnrs base) (demo counter) (prefix (relay) relay:)) (list (next) (relay:next) (get) (alias) (eq? get relay:get))",
        "write",
        "(1 2 2 2 #t)",
    );
}
#[test]
fn java_0818_librarytest_aliasesandreexportsshareonelibraryinstance_2() {
    check(
        "LibraryTest#aliasesAndReexportsShareOneLibraryInstance/2",
        "(library (demo counter (1 2)) (export next get (rename (get alias))) (import (rnrs base (6))) (define n 0) (define (get) n) (define (next) (set! n (+ n 1)) n))\n(library (relay) (export next get) (import (demo counter)))\n(import (rnrs base) (demo counter) (prefix (relay) relay:)) (list (next) (relay:next) (get) (alias) (eq? get relay:get))",
        "write",
        "(1 2 2 2 #t)",
    );
}
#[test]
fn java_0819_librarytest_exportedvariablesareimmutableeveninsidethedefininglibrary_1() {
    check(
        "LibraryTest#exportedVariablesAreImmutableEvenInsideTheDefiningLibrary/1",
        "(library (bad) (export n) (import (rnrs base)) (define n 1) (set! n 2)) (import (bad)) n",
        "error",
        "compile",
    );
}
#[test]
fn java_0820_librarytest_exportedvariablesareimmutableeveninsidethedefininglibrary_2() {
    check(
        "LibraryTest#exportedVariablesAreImmutableEvenInsideTheDefiningLibrary/2",
        "(library (bad) (export (rename (n count))) (import (rnrs base)) (define n 1) (define (unused) (set! n 2))) (import (bad)) count",
        "error",
        "compile",
    );
}
#[test]
fn java_0821_librarytest_exportedvariablesareimmutableeveninsidethedefininglibrary_3() {
    check(
        "LibraryTest#exportedVariablesAreImmutableEvenInsideTheDefiningLibrary/3",
        "(library (bad) (export change) (import (rnrs base)) (define n 1) (define-syntax change (syntax-rules () ((_ x) (set! n x))))) (import (bad)) (change 2)",
        "error",
        "compile",
    );
}
#[test]
fn java_0822_librarytest_exportedvariablesareimmutableeveninsidethedefininglibrary_4() {
    check(
        "LibraryTest#exportedVariablesAreImmutableEvenInsideTheDefiningLibrary/4",
        "(library (bad) (export get) (import (rnrs base)) (define n 1) (define-syntax get (syntax-rules () ((_) n))) (set! n 2)) (import (bad)) (get)",
        "error",
        "compile",
    );
}
#[test]
fn java_0823_librarytest_exportedvariablesareimmutableeveninsidethedefininglibrary_5() {
    check(
        "LibraryTest#exportedVariablesAreImmutableEvenInsideTheDefiningLibrary/5",
        "(library (good) (export get) (import (rnrs base)) (define n 1) (define (private) (set! n (+ n 1)) n) (define-syntax get (syntax-rules () ((_) (private))))) (import (good)) (get)",
        "write",
        "2",
    );
}
#[test]
fn java_0824_librarytest_exportedmacrosretainprivatevariablesandtransformers_1() {
    check(
        "LibraryTest#exportedMacrosRetainPrivateVariablesAndTransformers/1",
        "(library (demo macros) (export make add-secret) (import (rnrs base)) (define secret 7) (define (helper x) (+ x secret)) (define-syntax hidden (syntax-rules () ((_ x) (helper x)))) (define-syntax make (syntax-rules () ((_ x) (let ((temp x)) (cons temp (list secret)))))) (define-syntax add-secret (syntax-rules () ((_ x) (hidden x)))))\n(import (rnrs base) (demo macros)) (let ((secret 100) (helper #f) (hidden #f) (cons #f) (temp 200)) (list (make 3) (add-secret 3)))",
        "write",
        "((3 7) 10)",
    );
}
#[test]
fn java_0825_librarytest_exportedmacrosretainprivatevariablesandtransformers_2() {
    check(
        "LibraryTest#exportedMacrosRetainPrivateVariablesAndTransformers/2",
        "(library (demo macros) (export make add-secret) (import (rnrs base)) (define secret 7) (define (helper x) (+ x secret)) (define-syntax hidden (syntax-rules () ((_ x) (helper x)))) (define-syntax make (syntax-rules () ((_ x) (let ((temp x)) (cons temp (list secret)))))) (define-syntax add-secret (syntax-rules () ((_ x) (hidden x)))))\n(import (demo macros)) secret",
        "error",
        "compile",
    );
}
#[test]
fn java_0826_librarytest_exportedmacrosretainprivatevariablesandtransformers_3() {
    check(
        "LibraryTest#exportedMacrosRetainPrivateVariablesAndTransformers/3",
        "(library (demo macros) (export make add-secret) (import (rnrs base)) (define secret 7) (define (helper x) (+ x secret)) (define-syntax hidden (syntax-rules () ((_ x) (helper x)))) (define-syntax make (syntax-rules () ((_ x) (let ((temp x)) (cons temp (list secret)))))) (define-syntax add-secret (syntax-rules () ((_ x) (hidden x)))))\n(import (demo macros)) secret",
        "error_any",
        "",
    );
}
#[test]
fn java_0827_librarytest_versionreferencesselectthenewestcompatibleversion_1() {
    check(
        "LibraryTest#versionReferencesSelectTheNewestCompatibleVersion/1",
        "(library (versions (1 2)) (export n) (import (rnrs base)) (define n 12))\n(library (versions (2 0)) (export n) (import (rnrs base)) (define n 20))\n(import (versions)) n",
        "write",
        "20",
    );
}
#[test]
fn java_0828_librarytest_versionreferencesselectthenewestcompatibleversion_2() {
    check(
        "LibraryTest#versionReferencesSelectTheNewestCompatibleVersion/2",
        "(library (versions (1 2)) (export n) (import (rnrs base)) (define n 12))\n(library (versions (2 0)) (export n) (import (rnrs base)) (define n 20))\n(import (versions (1))) n",
        "write",
        "12",
    );
}
#[test]
fn java_0829_librarytest_versionreferencesselectthenewestcompatibleversion_3() {
    check(
        "LibraryTest#versionReferencesSelectTheNewestCompatibleVersion/3",
        "(library (versions (1 2)) (export n) (import (rnrs base)) (define n 12))\n(library (versions (2 0)) (export n) (import (rnrs base)) (define n 20))\n(import (versions ((<= 1) (>= 2)))) n",
        "write",
        "12",
    );
}
#[test]
fn java_0830_librarytest_versionreferencesselectthenewestcompatibleversion_4() {
    check(
        "LibraryTest#versionReferencesSelectTheNewestCompatibleVersion/4",
        "(library (versions (1 2)) (export n) (import (rnrs base)) (define n 12))\n(library (versions (2 0)) (export n) (import (rnrs base)) (define n 20))\n(import (versions (and (not (1)) (or (2) (3))))) n",
        "write",
        "20",
    );
}
#[test]
fn java_0831_librarytest_versionreferencesselectthenewestcompatibleversion_5() {
    check(
        "LibraryTest#versionReferencesSelectTheNewestCompatibleVersion/5",
        "(import (rnrs base (7))) 1",
        "error",
        "library",
    );
}
#[test]
fn java_0832_librarytest_versionreferencesselectthenewestcompatibleversion_6() {
    check(
        "LibraryTest#versionReferencesSelectTheNewestCompatibleVersion/6",
        "(import (rnrs base ((>= 7)))) 1",
        "error",
        "library",
    );
}
#[test]
fn java_0833_librarytest_versionreferencesselectthenewestcompatibleversion_7() {
    check(
        "LibraryTest#versionReferencesSelectTheNewestCompatibleVersion/7",
        "(import (rnrs base ((what 6)))) 1",
        "error",
        "library",
    );
}
#[test]
fn java_0834_librarytest_explicitlibrarywrapperdisambiguatesimportsetnames_1() {
    check(
        "LibraryTest#explicitLibraryWrapperDisambiguatesImportSetNames/1",
        "(library (only) (export n) (import (rnrs base)) (define n 4)) (import (library (only))) n",
        "write",
        "4",
    );
}
#[test]
fn java_0835_librarytest_explicitlibrarywrapperdisambiguatesimportsetnames_2() {
    check(
        "LibraryTest#explicitLibraryWrapperDisambiguatesImportSetNames/2",
        "(import (for (rnrs base) run expand)) (+ 1 2)",
        "write",
        "3",
    );
}
#[test]
fn java_0836_librarytest_explicitlibrarywrapperdisambiguatesimportsetnames_3() {
    check(
        "LibraryTest#explicitLibraryWrapperDisambiguatesImportSetNames/3",
        "(import (for (rnrs base) (meta 0))) (+ 1 2)",
        "write",
        "3",
    );
}
#[test]
fn java_0837_librarytest_explicitlibrarywrapperdisambiguatesimportsetnames_4() {
    check(
        "LibraryTest#explicitLibraryWrapperDisambiguatesImportSetNames/4",
        "(import (for (rnrs base) (meta 2))) 1",
        "write",
        "1",
    );
}
#[test]
fn java_0838_librarytest_malformedexportscyclesandimportconflictsarerejectedbeforeexecution_1() {
    check(
        "LibraryTest#malformedExportsCyclesAndImportConflictsAreRejectedBeforeExecution/1",
        "(library (bad) (export missing) (import (rnrs base))) (import (bad)) 1",
        "error",
        "library",
    );
}
#[test]
fn java_0839_librarytest_malformedexportscyclesandimportconflictsarerejectedbeforeexecution_2() {
    check(
        "LibraryTest#malformedExportsCyclesAndImportConflictsAreRejectedBeforeExecution/2",
        "(library (bad) (export (rename (n v) (m v))) (import (rnrs base)) (define n 1) (define m 2)) (import (bad)) v",
        "error",
        "library",
    );
}
#[test]
fn java_0840_librarytest_malformedexportscyclesandimportconflictsarerejectedbeforeexecution_3() {
    check(
        "LibraryTest#malformedExportsCyclesAndImportConflictsAreRejectedBeforeExecution/3",
        "(library (a) (export) (import (b))) (library (b) (export) (import (a))) (import (a)) 1",
        "error",
        "library",
    );
}
#[test]
fn java_0841_librarytest_malformedexportscyclesandimportconflictsarerejectedbeforeexecution_4() {
    check(
        "LibraryTest#malformedExportsCyclesAndImportConflictsAreRejectedBeforeExecution/4",
        "(library (a) (export n) (import (rnrs base)) (define n 1)) (library (b) (export n) (import (rnrs base)) (define n 2)) (import (a) (b)) n",
        "error",
        "library",
    );
}
#[test]
fn java_0842_librarytest_malformedexportscyclesandimportconflictsarerejectedbeforeexecution_5() {
    check(
        "LibraryTest#malformedExportsCyclesAndImportConflictsAreRejectedBeforeExecution/5",
        "(library (rnrs fake) (export) (import)) (import (rnrs fake)) 1",
        "error",
        "library",
    );
}
#[test]
fn java_0843_librarytest_malformedexportscyclesandimportconflictsarerejectedbeforeexecution_6() {
    check(
        "LibraryTest#malformedExportsCyclesAndImportConflictsAreRejectedBeforeExecution/6",
        "(library (a) (export) (import)) (library (a) (export) (import)) (import (a)) 1",
        "error",
        "library",
    );
}
#[test]
fn java_0844_librarytest_malformedexportscyclesandimportconflictsarerejectedbeforeexecution_7() {
    check(
        "LibraryTest#malformedExportsCyclesAndImportConflictsAreRejectedBeforeExecution/7",
        "(import (missing)) 1",
        "error",
        "library",
    );
}
#[test]
fn java_0845_librarytest_libraryclosuresuseseparateglobalcellsandallowmutualrecursion_1() {
    check(
        "LibraryTest#libraryClosuresUseSeparateGlobalCellsAndAllowMutualRecursion/1",
        "(library (private) (export get even) (import (rnrs base)) (define x 1) (define (get) x) (define (even n) (if (= n 0) #t (odd (- n 1)))) (define (odd n) (if (= n 0) #f (even (- n 1))))) (import (rnrs base) (private)) (define x 99) (list (get) (even 10000))",
        "write",
        "(1 #t)",
    );
}
#[test]
fn java_0846_librarytest_quasiquotemarkersfollowimportedidentityandretaintheirsourcespelling_1() {
    check(
        "LibraryTest#quasiquoteMarkersFollowImportedIdentityAndRetainTheirSourceSpelling/1",
        "(import (prefix (rnrs base) s:)) (s:quasiquote (1 (s:unquote (s:+ 1 1)) (s:unquote-splicing (s:list 3 4))))",
        "write",
        "(1 2 3 4)",
    );
}
#[test]
fn java_0847_librarytest_quasiquotemarkersfollowimportedidentityandretaintheirsourcespelling_2() {
    check(
        "LibraryTest#quasiquoteMarkersFollowImportedIdentityAndRetainTheirSourceSpelling/2",
        "(import (prefix (rnrs base) s:)) (s:quasiquote (s:quasiquote (s:unquote x)))",
        "write",
        "(s:quasiquote (s:unquote x))",
    );
}
#[test]
fn java_0848_librarytest_quasiquotemarkersfollowimportedidentityandretaintheirsourcespelling_3() {
    check(
        "LibraryTest#quasiquoteMarkersFollowImportedIdentityAndRetainTheirSourceSpelling/3",
        "(import (rnrs base)) (let ((unquote 3)) (quasiquote (unquote x)))",
        "write",
        "(unquote x)",
    );
}
#[test]
fn java_0849_listprefixtraversaltest_officialforallexampleandexistsdonotinspectunuseddottedsuffixes_1()
 {
    check(
        "ListPrefixTraversalTest#officialForAllExampleAndExistsDoNotInspectUnusedDottedSuffixes/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (for-all even? '(3 1 4 1 5 9 . 2))",
        "write",
        "#f",
    );
}
#[test]
fn java_0850_listprefixtraversaltest_officialforallexampleandexistsdonotinspectunuseddottedsuffixes_2()
 {
    check(
        "ListPrefixTraversalTest#officialForAllExampleAndExistsDoNotInspectUnusedDottedSuffixes/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (exists (lambda (n) (and (even? n) n)) '(1 2 . bad))",
        "write",
        "2",
    );
}
#[test]
fn java_0851_listprefixtraversaltest_officialforallexampleandexistsdonotinspectunuseddottedsuffixes_3()
 {
    check(
        "ListPrefixTraversalTest#officialForAllExampleAndExistsDoNotInspectUnusedDottedSuffixes/3",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (for-all (lambda (x y) #f) '(1) '(2 3 . bad))",
        "write",
        "#f",
    );
}
#[test]
fn java_0852_listprefixtraversaltest_officialforallexampleandexistsdonotinspectunuseddottedsuffixes_4()
 {
    check(
        "ListPrefixTraversalTest#officialForAllExampleAndExistsDoNotInspectUnusedDottedSuffixes/4",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (exists (lambda (x y) 42) '(1 2 . bad) '(3))",
        "write",
        "42",
    );
}
#[test]
fn java_0853_listprefixtraversaltest_searchingstopsatthefoundelementandretainsoriginalidentity_1() {
    check(
        "ListPrefixTraversalTest#searchingStopsAtTheFoundElementAndRetainsOriginalIdentity/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (find even? '(1 4 . bad))",
        "write",
        "4",
    );
}
#[test]
fn java_0854_listprefixtraversaltest_searchingstopsatthefoundelementandretainsoriginalidentity_2() {
    check(
        "ListPrefixTraversalTest#searchingStopsAtTheFoundElementAndRetainsOriginalIdentity/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (memp even? '(1 4 . bad))",
        "write",
        "(4 . bad)",
    );
}
#[test]
fn java_0855_listprefixtraversaltest_searchingstopsatthefoundelementandretainsoriginalidentity_3() {
    check(
        "ListPrefixTraversalTest#searchingStopsAtTheFoundElementAndRetainsOriginalIdentity/3",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (assp even? '((1 . a) (2 . b) . bad))",
        "write",
        "(2 . b)",
    );
}
#[test]
fn java_0856_listprefixtraversaltest_searchingstopsatthefoundelementandretainsoriginalidentity_4() {
    check(
        "ListPrefixTraversalTest#searchingStopsAtTheFoundElementAndRetainsOriginalIdentity/4",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (let ((xs (cons 1 (cons 4 'bad)))) (eq? (memp even? xs) (cdr xs)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0857_listprefixtraversaltest_searchingstopsatthefoundelementandretainsoriginalidentity_5() {
    check(
        "ListPrefixTraversalTest#searchingStopsAtTheFoundElementAndRetainsOriginalIdentity/5",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (let* ((entry (cons 2 42)) (xs (cons entry 'bad))) (eq? entry (assp even? xs)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0858_listprefixtraversaltest_circularunvisitedsuffixesdonotpreventsuccessfulsearches_1() {
    check(
        "ListPrefixTraversalTest#circularUnvisitedSuffixesDoNotPreventSuccessfulSearches/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (define xs (list 2)) (set-cdr! xs xs) (define ys (list (cons 2 42))) (set-cdr! ys ys) (list (find even? xs) (eq? xs (memp even? xs)) (assp even? ys) (for-all odd? xs) (exists even? xs))",
        "write",
        "(2 #t (2 . 42) #f #t)",
    );
}
#[test]
fn java_0859_listprefixtraversaltest_reachedmalformedtailsandentriesraiseassertions_1() {
    check(
        "ListPrefixTraversalTest#reachedMalformedTailsAndEntriesRaiseAssertions/1 [输入 1]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (find even? '(1 3 . bad)) #f)",
        "write",
        "#t",
    );
    check(
        "ListPrefixTraversalTest#reachedMalformedTailsAndEntriesRaiseAssertions/1 [输入 2]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (memp even? '(1 3 . bad)) #f)",
        "write",
        "#t",
    );
    check(
        "ListPrefixTraversalTest#reachedMalformedTailsAndEntriesRaiseAssertions/1 [输入 3]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (assp even? '((1 . a) (3 . b) . bad)) #f)",
        "write",
        "#t",
    );
    check(
        "ListPrefixTraversalTest#reachedMalformedTailsAndEntriesRaiseAssertions/1 [输入 4]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (assp even? '(bad)) #f)",
        "write",
        "#t",
    );
    check(
        "ListPrefixTraversalTest#reachedMalformedTailsAndEntriesRaiseAssertions/1 [输入 5]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (for-all even? '(2 4 . bad)) #f)",
        "write",
        "#t",
    );
    check(
        "ListPrefixTraversalTest#reachedMalformedTailsAndEntriesRaiseAssertions/1 [输入 6]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (exists even? '(1 3 . bad)) #f)",
        "write",
        "#t",
    );
    check(
        "ListPrefixTraversalTest#reachedMalformedTailsAndEntriesRaiseAssertions/1 [输入 7]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (for-all (lambda (x y) #t) '(1) '(2 3)) #f)",
        "write",
        "#t",
    );
    check(
        "ListPrefixTraversalTest#reachedMalformedTailsAndEntriesRaiseAssertions/1 [输入 8]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (exists (lambda (x y) #f) '(1 2) '(3)) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0860_listprefixtraversaltest_emptylistsandargumentchecksremainconsistent_1() {
    check(
        "ListPrefixTraversalTest#emptyListsAndArgumentChecksRemainConsistent/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (list (for-all values '() '()) (exists values '() '()) (find values '()) (memp values '()) (assp values '()))",
        "write",
        "(#t #f #f #f #f)",
    );
}
#[test]
fn java_0861_listprefixtraversaltest_emptylistsandargumentchecksremainconsistent_2() {
    check(
        "ListPrefixTraversalTest#emptyListsAndArgumentChecksRemainConsistent/2 [输入 1]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (for-all values) #f)",
        "write",
        "#t",
    );
    check(
        "ListPrefixTraversalTest#emptyListsAndArgumentChecksRemainConsistent/2 [输入 2]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (exists values) #f)",
        "write",
        "#t",
    );
    check(
        "ListPrefixTraversalTest#emptyListsAndArgumentChecksRemainConsistent/2 [输入 3]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (for-all #f '()) #f)",
        "write",
        "#t",
    );
    check(
        "ListPrefixTraversalTest#emptyListsAndArgumentChecksRemainConsistent/2 [输入 4]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (exists #f '()) #f)",
        "write",
        "#t",
    );
    check(
        "ListPrefixTraversalTest#emptyListsAndArgumentChecksRemainConsistent/2 [输入 5]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (find #f '()) #f)",
        "write",
        "#t",
    );
    check(
        "ListPrefixTraversalTest#emptyListsAndArgumentChecksRemainConsistent/2 [输入 6]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (memp #f '()) #f)",
        "write",
        "#t",
    );
    check(
        "ListPrefixTraversalTest#emptyListsAndArgumentChecksRemainConsistent/2 [输入 7]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (assp #f '()) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0862_listprefixtraversaltest_finalpredicatecallsremainpropertailcallsandpropagatevalues_1()
{
    check(
        "ListPrefixTraversalTest#finalPredicateCallsRemainProperTailCallsAndPropagateValues/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (let loop ((n 10000)) (if (= n 0) 42 (for-all (lambda (x y) (exists (lambda (z) (loop (- n 1))) (list (+ x y)))) '(1) '(2))))",
        "write",
        "42",
    );
}
#[test]
fn java_0863_listprefixtraversaltest_finalpredicatecallsremainpropertailcallsandpropagatevalues_3()
{
    check(
        "ListPrefixTraversalTest#finalPredicateCallsRemainProperTailCallsAndPropagateValues/3",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (for-all (lambda (x) (values 1 2)) '(1))",
        "value_count",
        "2",
    );
}
#[test]
fn java_0864_listprefixtraversaltest_finalpredicatecallsremainpropertailcallsandpropagatevalues_4()
{
    check(
        "ListPrefixTraversalTest#finalPredicateCallsRemainProperTailCallsAndPropagateValues/4",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (exists (lambda (x) (values)) '(1))",
        "value_count",
        "0",
    );
}
#[test]
fn java_0865_listprefixtraversaltest_handlersandcontinuationescapesareintheoriginaldynamicenvironment_1()
 {
    check(
        "ListPrefixTraversalTest#handlersAndContinuationEscapesAreInTheOriginalDynamicEnvironment/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (guard (c ((eq? c 'sentinel) 42)) (find (lambda (x) (raise 'sentinel)) '(1 . bad)))",
        "write",
        "42",
    );
}
#[test]
fn java_0866_listprefixtraversaltest_handlersandcontinuationescapesareintheoriginaldynamicenvironment_2()
 {
    check(
        "ListPrefixTraversalTest#handlersAndContinuationEscapesAreInTheOriginalDynamicEnvironment/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (call/cc (lambda (escape) (assp (lambda (x) (escape 42)) '((1 . 2) . bad))))",
        "write",
        "42",
    );
}
#[test]
fn java_0867_listprefixtraversaltest_handlersandcontinuationescapesareintheoriginaldynamicenvironment_3()
 {
    check(
        "ListPrefixTraversalTest#handlersAndContinuationEscapesAreInTheOriginalDynamicEnvironment/3",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (eval '(choose even? '(1 4 . bad)) (environment '(rename (rnrs) (find choose))))",
        "write",
        "4",
    );
}
#[test]
fn java_0868_listprefixtraversaltest_unsuccessfulcircularsearchesstillobeytheinstructionbudget_3() {
    check(
        "ListPrefixTraversalTest#unsuccessfulCircularSearchesStillObeyTheInstructionBudget/3",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs eval)) (+ 40 2)",
        "write",
        "42",
    );
}
#[test]
fn java_0869_listutilitycontracttest_traversalorderaccumulatorslotsandmultipleinputlistsmatchindependentmodel_1()
 {
    check(
        "ListUtilityContractTest#traversalOrderAccumulatorSlotsAndMultipleInputListsMatchIndependentModel/1",
        "(import (rnrs) (rnrs mutable-pairs)) (list (fold-left (lambda (a x y) (list (+ (car a) x y) (+ (cadr a) 1))) '(0 7) '(1 2 3) '(4 5 6)) (fold-right (lambda (x y a) (append a (list y x))) '(10) '(1 2 3) '(4 5 6)))",
        "write",
        "((21 10) (10 6 3 5 2 4 1))",
    );
}
#[test]
fn java_0870_listutilitycontracttest_traversalorderaccumulatorslotsandmultipleinputlistsmatchindependentmodel_2()
 {
    check(
        "ListUtilityContractTest#traversalOrderAccumulatorSlotsAndMultipleInputListsMatchIndependentModel/2",
        "(import (rnrs) (rnrs mutable-pairs)) (define left '()) (define right '()) (fold-left (lambda (a x) (set! left (cons x left)) a) 0 '(1 2 3)) (fold-right (lambda (x a) (set! right (cons x right)) a) 0 '(10 20 30)) (list left right)",
        "write",
        "((3 2 1) (10 20 30))",
    );
}
#[test]
fn java_0871_listutilitycontracttest_membershipandassociationsusetheirspecifiedequalityandreturnoriginalcells_3()
 {
    check(
        "ListUtilityContractTest#membershipAndAssociationsUseTheirSpecifiedEqualityAndReturnOriginalCells/3 [输入 1]",
        "(import (rnrs) (rnrs mutable-pairs)) (assoc 'a '((a . 1) bad . ignored))",
        "write",
        "(a . 1)",
    );
    check(
        "ListUtilityContractTest#membershipAndAssociationsUseTheirSpecifiedEqualityAndReturnOriginalCells/3 [输入 2]",
        "(import (rnrs) (rnrs mutable-pairs)) (assv 'a '((a . 1) bad . ignored))",
        "write",
        "(a . 1)",
    );
    check(
        "ListUtilityContractTest#membershipAndAssociationsUseTheirSpecifiedEqualityAndReturnOriginalCells/3 [输入 3]",
        "(import (rnrs) (rnrs mutable-pairs)) (assq 'a '((a . 1) bad . ignored))",
        "write",
        "(a . 1)",
    );
}
#[test]
fn java_0872_listutilitycontracttest_capturedcallbacksdonotmutatepreviouslyreturnedmapfilterpartitionorremovalresults_1()
 {
    check(
        "ListUtilityContractTest#capturedCallbacksDoNotMutatePreviouslyReturnedMapFilterPartitionOrRemovalResults/1 [输入 1]",
        "(import (rnrs) (rnrs mutable-pairs)) (define saved #f) (define first #f) (define phase 0) (define (proc x) (if (= x 1) (call/cc (lambda (k) (set! saved k) #t)) #t)) (define result #f) (set! result (map proc '(1 2))) (if (= phase 0) (begin (set! first result) (set! phase 1) (saved #f)) (list first result))",
        "write",
        "((#t #t) (#f #t))",
    );
    check(
        "ListUtilityContractTest#capturedCallbacksDoNotMutatePreviouslyReturnedMapFilterPartitionOrRemovalResults/1 [输入 2]",
        "(import (rnrs) (rnrs mutable-pairs)) (define saved #f) (define first #f) (define phase 0) (define (proc x) (if (= x 1) (call/cc (lambda (k) (set! saved k) #t)) #t)) (define result #f) (set! result (vector-map proc '#(1 2))) (if (= phase 0) (begin (set! first result) (set! phase 1) (saved #f)) (list first result))",
        "write",
        "(#(#t #t) #(#f #t))",
    );
    check(
        "ListUtilityContractTest#capturedCallbacksDoNotMutatePreviouslyReturnedMapFilterPartitionOrRemovalResults/1 [输入 3]",
        "(import (rnrs) (rnrs mutable-pairs)) (define saved #f) (define first #f) (define phase 0) (define (proc x) (if (= x 1) (call/cc (lambda (k) (set! saved k) #t)) #t)) (define result #f) (set! result (filter proc '(1 2))) (if (= phase 0) (begin (set! first result) (set! phase 1) (saved #f)) (list first result))",
        "write",
        "((1 2) (2))",
    );
    check(
        "ListUtilityContractTest#capturedCallbacksDoNotMutatePreviouslyReturnedMapFilterPartitionOrRemovalResults/1 [输入 4]",
        "(import (rnrs) (rnrs mutable-pairs)) (define saved #f) (define first #f) (define phase 0) (define (proc x) (if (= x 1) (call/cc (lambda (k) (set! saved k) #t)) #t)) (define result #f) (set! result (remp proc '(1 2))) (if (= phase 0) (begin (set! first result) (set! phase 1) (saved #f)) (list first result))",
        "write",
        "(() (1))",
    );
    check(
        "ListUtilityContractTest#capturedCallbacksDoNotMutatePreviouslyReturnedMapFilterPartitionOrRemovalResults/1 [输入 5]",
        "(import (rnrs) (rnrs mutable-pairs)) (define saved #f) (define first #f) (define phase 0) (define (proc x) (if (= x 1) (call/cc (lambda (k) (set! saved k) #t)) #t)) (define result #f) (set! result (call-with-values (lambda () (partition proc '(1 2))) list)) (if (= phase 0) (begin (set! first result) (set! phase 1) (saved #f)) (list first result))",
        "write",
        "(((1 2) ()) ((2) (1)))",
    );
}
#[test]
fn java_0873_logarithmbasetest_positivebasesnanandargumentchecksremainintact_1() {
    check(
        "LogarithmBaseTest#positiveBasesNanAndArgumentChecksRemainIntact/1",
        "(import (rnrs)) (list (= (log 4 2) 2) (= (log 4.0 2.0) 2) (nan? (log 2 +nan.0)) (guard (c ((assertion-violation? c) #t)) (log 2 'bad)) (guard (c ((assertion-violation? c) #t)) (log 'bad 2)) (guard (c ((assertion-violation? c) #t)) (log 2 3 4)))",
        "write",
        "(#t #t #t #t #t #t)",
    );
}
#[test]
fn java_0874_logarithmzerotest_inexactzeroandtinynonzeroexactinputskeeptheirdistinctdomains_1() {
    check(
        "LogarithmZeroTest#inexactZeroAndTinyNonzeroExactInputsKeepTheirDistinctDomains/1",
        "(import (rnrs)) (let ((tiny (expt 10 -400))) (list (eqv? (log 0.0) -inf.0) (eqv? (log -0.0) -inf.0) (finite? (log tiny)) (finite? (real-part (log (- tiny)))) (= (log tiny tiny) 1)))",
        "write",
        "(#t #t #t #t #t)",
    );
}
#[test]
fn java_0875_logarithmzerotest_theassertionisnoncontinuableandunwindsitsdynamicextent_1() {
    check(
        "LogarithmZeroTest#theAssertionIsNoncontinuableAndUnwindsItsDynamicExtent/1",
        "(import (rnrs)) (let ((events '())) (let ((answer (guard (c ((assertion-violation? c) (and (condition? c) (serious-condition? c) (message-condition? c))) (else #f)) (dynamic-wind (lambda () (set! events (cons 'before events))) (lambda () (log 0 1+i)) (lambda () (set! events (cons 'after events))))))) (list answer (reverse events))))",
        "write",
        "(#t (before after))",
    );
}
#[test]
fn java_0876_logarithmzerotest_theassertionisnoncontinuableandunwindsitsdynamicextent_2() {
    check(
        "LogarithmZeroTest#theAssertionIsNoncontinuableAndUnwindsItsDynamicExtent/2",
        "(import (rnrs)) (guard (c ((non-continuable-violation? c) #t) (else #f)) (with-exception-handler (lambda (c) 'returned) (lambda () (log 0))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0877_logarithmzerotest_unhandledassertionsretainsourcelocationsanddonotpoisontheengine_1() {
    check(
        "LogarithmZeroTest#unhandledAssertionsRetainSourceLocationsAndDoNotPoisonTheEngine/1 [输入 1]",
        "(import (rnrs))\n(log 0)",
        "error_any",
        "",
    );
    check(
        "LogarithmZeroTest#unhandledAssertionsRetainSourceLocationsAndDoNotPoisonTheEngine/1 [输入 2]",
        "(import (rnrs))\n(log 0 1+i)",
        "error_any",
        "",
    );
    check(
        "LogarithmZeroTest#unhandledAssertionsRetainSourceLocationsAndDoNotPoisonTheEngine/1 [输入 3]",
        "(import (rnrs))\n(log 1+i 0)",
        "error_any",
        "",
    );
}
#[test]
fn java_0878_logarithmzerotest_unhandledassertionsretainsourcelocationsanddonotpoisontheengine_2() {
    check(
        "LogarithmZeroTest#unhandledAssertionsRetainSourceLocationsAndDoNotPoisonTheEngine/2 [输入 1]",
        "(import (rnrs))\n(log 0)",
        "error",
        "assertion",
    );
    check(
        "LogarithmZeroTest#unhandledAssertionsRetainSourceLocationsAndDoNotPoisonTheEngine/2 [输入 2]",
        "(import (rnrs))\n(log 0 1+i)",
        "error",
        "assertion",
    );
    check(
        "LogarithmZeroTest#unhandledAssertionsRetainSourceLocationsAndDoNotPoisonTheEngine/2 [输入 3]",
        "(import (rnrs))\n(log 1+i 0)",
        "error",
        "assertion",
    );
}
#[test]
fn java_0879_logarithmzerotest_unhandledassertionsretainsourcelocationsanddonotpoisontheengine_6() {
    check(
        "LogarithmZeroTest#unhandledAssertionsRetainSourceLocationsAndDoNotPoisonTheEngine/6 [输入 1]",
        "(import (rnrs)) (+ 40 2)",
        "write",
        "42",
    );
    check(
        "LogarithmZeroTest#unhandledAssertionsRetainSourceLocationsAndDoNotPoisonTheEngine/6 [输入 2]",
        "(import (rnrs)) (+ 40 2)",
        "write",
        "42",
    );
    check(
        "LogarithmZeroTest#unhandledAssertionsRetainSourceLocationsAndDoNotPoisonTheEngine/6 [输入 3]",
        "(import (rnrs)) (+ 40 2)",
        "write",
        "42",
    );
}
#[test]
fn java_0880_logarithmzerotest_renamedimportsanddynamicevaluationsharethedomaincheck_1() {
    check(
        "LogarithmZeroTest#renamedImportsAndDynamicEvaluationShareTheDomainCheck/1",
        "(import (rnrs) (rename (only (rnrs base) log) (log ln))) (guard (c ((assertion-violation? c) #t) (else #f)) (ln 0) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0881_logarithmzerotest_renamedimportsanddynamicevaluationsharethedomaincheck_2() {
    check(
        "LogarithmZeroTest#renamedImportsAndDynamicEvaluationShareTheDomainCheck/2",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) (eval '(log 1+i 0) (environment '(rnrs))) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0882_logarithmzerotest_othernumericprocedurescontinuetoacceptexactzero_1() {
    check(
        "LogarithmZeroTest#otherNumericProceduresContinueToAcceptExactZero/1",
        "(import (rnrs)) (list (sqrt 0) (exp 0) (sin 0) (cos 0) (atan 0) (magnitude 0))",
        "write",
        "(0 1.0 0.0 1.0 0.0 0)",
    );
}
#[test]
fn java_0883_macroliteralidentitytest_repeatedliteralentriesarelegalinsyntaxcaseandemptyclauses_1()
{
    check(
        "MacroLiteralIdentityTest#repeatedLiteralEntriesAreLegalInSyntaxCaseAndEmptyClauses/1",
        "(import (rnrs)) (list (syntax-case #'tag (tag tag) (tag 'yes) (_ 'no)) (syntax-case #'other (tag tag) (tag 'yes) (_ 'no)))",
        "write",
        "(yes no)",
    );
}
#[test]
fn java_0884_macroliteralidentitytest_repeatedliteralentriesarelegalinsyntaxcaseandemptyclauses_2()
{
    check(
        "MacroLiteralIdentityTest#repeatedLiteralEntriesAreLegalInSyntaxCaseAndEmptyClauses/2",
        "(import (rnrs)) (guard (c ((syntax-violation? c) #t)) (syntax-case #'tag (tag tag)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0885_macroliteralidentitytest_generatedsyntaxcaseusesmarkstorecognizeliteralmembership_1() {
    check(
        "MacroLiteralIdentityTest#generatedSyntaxCaseUsesMarksToRecognizeLiteralMembership/1",
        "(import (rnrs)) (let ((x 1)) (let-syntax ((make (syntax-rules () ((_ p) (syntax-case #'9 (x) (p 'variable) (_ 'other)))))) (let ((x 2)) (make x))))",
        "write",
        "variable",
    );
}
#[test]
fn java_0886_macroliteralidentitytest_samenamedliteralswithdifferentmarkscancoexist_1() {
    check(
        "MacroLiteralIdentityTest#sameNamedLiteralsWithDifferentMarksCanCoexist/1",
        "(import (rnrs)) (let ((x 1)) (let-syntax ((make (syntax-rules () ((_ p) (syntax-case #'9 (x p) (p 'variable) (_ 'other)))))) (let ((x 2)) (make x))))",
        "write",
        "other",
    );
}
#[test]
fn java_0887_macroliteralidentitytest_literalmembershipdoesnotuseimportaliasbindingequality_1() {
    check(
        "MacroLiteralIdentityTest#literalMembershipDoesNotUseImportAliasBindingEquality/1",
        "(import (rnrs) (rename (only (rnrs) car) (car first))) (syntax-case #'unknown (first) (car 'variable) (_ 'literal))",
        "write",
        "variable",
    );
}
#[test]
fn java_0888_macroliteralidentitytest_matchedliteralsstillcomparetheusesitelexicalbinding_1() {
    check(
        "MacroLiteralIdentityTest#matchedLiteralsStillCompareTheUseSiteLexicalBinding/1",
        "(import (rnrs)) (let ((tag 1)) (let-syntax ((m (syntax-rules (tag tag) ((_ tag) 'yes) ((_ x) 'no)))) (list (m tag) (let ((tag 2)) (m tag)))))",
        "write",
        "(yes no)",
    );
}
#[test]
fn java_0889_macroliteralidentitytest_matchedliteralsstillcomparetheusesitelexicalbinding_2() {
    check(
        "MacroLiteralIdentityTest#matchedLiteralsStillCompareTheUseSiteLexicalBinding/2",
        "(import (rnrs)) (let ((tag 1)) (let ((original #'tag)) (list (syntax-case original (tag tag) (tag 'yes) (_ 'no)) (let ((tag 2)) (syntax-case original (tag tag) (tag 'yes) (_ 'no))))))",
        "write",
        "(yes no)",
    );
}
#[test]
fn java_0890_macroliteralidentitytest_auxiliaryandnonidentifierliteralsremainsyntaxviolations_1() {
    check(
        "MacroLiteralIdentityTest#auxiliaryAndNonIdentifierLiteralsRemainSyntaxViolations/1 [输入 1]",
        "(import (rnrs)) (define-syntax m (syntax-rules (_) ((_ x) x))) (m 1)",
        "error",
        "syntax",
    );
    check(
        "MacroLiteralIdentityTest#auxiliaryAndNonIdentifierLiteralsRemainSyntaxViolations/1 [输入 2]",
        "(import (rnrs)) (define-syntax m (syntax-rules (...) ((_ x) x))) (m 1)",
        "error",
        "syntax",
    );
    check(
        "MacroLiteralIdentityTest#auxiliaryAndNonIdentifierLiteralsRemainSyntaxViolations/1 [输入 3]",
        "(import (rnrs)) (define-syntax m (syntax-rules (1) ((_ x) x))) (m 1)",
        "error",
        "syntax",
    );
}
#[test]
fn java_0891_macroliteralidentitytest_auxiliaryandnonidentifierliteralsremainsyntaxviolations_2() {
    check(
        "MacroLiteralIdentityTest#auxiliaryAndNonIdentifierLiteralsRemainSyntaxViolations/2 [输入 1]",
        "(import (rnrs)) (define-syntax m (syntax-rules (_) ((_ x) x))) (m 1)",
        "error_any",
        "",
    );
    check(
        "MacroLiteralIdentityTest#auxiliaryAndNonIdentifierLiteralsRemainSyntaxViolations/2 [输入 2]",
        "(import (rnrs)) (define-syntax m (syntax-rules (...) ((_ x) x))) (m 1)",
        "error_any",
        "",
    );
    check(
        "MacroLiteralIdentityTest#auxiliaryAndNonIdentifierLiteralsRemainSyntaxViolations/2 [输入 3]",
        "(import (rnrs)) (define-syntax m (syntax-rules (1) ((_ x) x))) (m 1)",
        "error_any",
        "",
    );
}
#[test]
fn java_0892_macroliteralidentitytest_auxiliaryandnonidentifierliteralsremainsyntaxviolations_3() {
    check(
        "MacroLiteralIdentityTest#auxiliaryAndNonIdentifierLiteralsRemainSyntaxViolations/3 [输入 1]",
        "(import (rnrs)) (syntax-case #'x (_) (_ 1))",
        "error",
        "syntax",
    );
    check(
        "MacroLiteralIdentityTest#auxiliaryAndNonIdentifierLiteralsRemainSyntaxViolations/3 [输入 2]",
        "(import (rnrs)) (syntax-case #'x (...) (_ 1))",
        "error",
        "syntax",
    );
    check(
        "MacroLiteralIdentityTest#auxiliaryAndNonIdentifierLiteralsRemainSyntaxViolations/3 [输入 3]",
        "(import (rnrs)) (syntax-case #'x (1) (_ 1))",
        "error",
        "syntax",
    );
}
#[test]
fn java_0893_macroliteralidentitytest_auxiliaryandnonidentifierliteralsremainsyntaxviolations_4() {
    check(
        "MacroLiteralIdentityTest#auxiliaryAndNonIdentifierLiteralsRemainSyntaxViolations/4 [输入 1]",
        "(import (rnrs)) (syntax-case #'x (_) (_ 1))",
        "error_any",
        "",
    );
    check(
        "MacroLiteralIdentityTest#auxiliaryAndNonIdentifierLiteralsRemainSyntaxViolations/4 [输入 2]",
        "(import (rnrs)) (syntax-case #'x (...) (_ 1))",
        "error_any",
        "",
    );
    check(
        "MacroLiteralIdentityTest#auxiliaryAndNonIdentifierLiteralsRemainSyntaxViolations/4 [输入 3]",
        "(import (rnrs)) (syntax-case #'x (1) (_ 1))",
        "error_any",
        "",
    );
}
#[test]
fn java_0894_macrotemplatevalidationtest_unselectedandemptyclausescannothideinvalidtemplatedimensions_1()
 {
    check(
        "MacroTemplateValidationTest#unselectedAndEmptyClausesCannotHideInvalidTemplateDimensions/1",
        "(import (rnrs)) (define-syntax m (syntax-rules () ((_ (x ...)) x) ((_ x) 'ok))) (m 1)",
        "error",
        "syntax",
    );
}
#[test]
fn java_0895_macrotemplatevalidationtest_unselectedandemptyclausescannothideinvalidtemplatedimensions_2()
 {
    check(
        "MacroTemplateValidationTest#unselectedAndEmptyClausesCannotHideInvalidTemplateDimensions/2",
        "(import (rnrs)) (define-syntax m (syntax-rules () ((_ (x ...)) x) ((_ x) 'ok))) (m 1)",
        "error_any",
        "",
    );
}
#[test]
fn java_0896_macrotemplatevalidationtest_unselectedandemptyclausescannothideinvalidtemplatedimensions_3()
 {
    check(
        "MacroTemplateValidationTest#unselectedAndEmptyClausesCannotHideInvalidTemplateDimensions/3",
        "(import (rnrs)) (define-syntax m (syntax-rules () ((_ (x ...)) '(x ... ...)))) (m ())",
        "error",
        "syntax",
    );
}
#[test]
fn java_0897_macrotemplatevalidationtest_unselectedandemptyclausescannothideinvalidtemplatedimensions_4()
 {
    check(
        "MacroTemplateValidationTest#unselectedAndEmptyClausesCannotHideInvalidTemplateDimensions/4",
        "(import (rnrs)) (define-syntax m (syntax-rules () ((_ (x ...)) '(x ... ...)))) (m ())",
        "error_any",
        "",
    );
}
#[test]
fn java_0898_macrotemplatevalidationtest_unselectedandemptyclausescannothideinvalidtemplatedimensions_5()
 {
    check(
        "MacroTemplateValidationTest#unselectedAndEmptyClausesCannotHideInvalidTemplateDimensions/5",
        "(import (rnrs)) (define-syntax m (syntax-rules () ((_ ((x ...) ...)) '((x ...) ... ...)))) (m ())",
        "error",
        "syntax",
    );
}
#[test]
fn java_0899_macrotemplatevalidationtest_unselectedandemptyclausescannothideinvalidtemplatedimensions_6()
 {
    check(
        "MacroTemplateValidationTest#unselectedAndEmptyClausesCannotHideInvalidTemplateDimensions/6",
        "(import (rnrs)) (define-syntax m (syntax-rules () ((_ ((x ...) ...)) '((x ...) ... ...)))) (m ())",
        "error_any",
        "",
    );
}
#[test]
fn java_0900_macrotemplatevalidationtest_evalconvertsdefinitiontimeerrorstocatchablesyntaxconditions_1()
 {
    check(
        "MacroTemplateValidationTest#evalConvertsDefinitionTimeErrorsToCatchableSyntaxConditions/1",
        "(import (rnrs) (rnrs eval)) (guard (c ((syntax-violation? c) #t) (else #f)) (eval '(let () (define-syntax m (syntax-rules () ((_ (x ...)) x))) 'wrong) (environment '(rnrs))) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0901_macrotemplatevalidationtest_validnestedandemptyrepetitionsremainlegal_1() {
    check(
        "MacroTemplateValidationTest#validNestedAndEmptyRepetitionsRemainLegal/1",
        "(import (rnrs)) (define-syntax flatten (syntax-rules () ((_ ((x ...) ...)) '(x ... ...)))) (define-syntax nested (syntax-rules () ((_ ((x ...) ...)) '((x ...) ...)))) (list (flatten ()) (flatten (() (1 2) () (3))) (list (nested ((1) (2 3))) (nested ())))",
        "write",
        "(() (1 2 3) (((1) (2 3)) ()))",
    );
}
#[test]
fn java_0902_macrotemplatevalidationtest_lowerrankvariablescanbroadcastundercontrollingellipses_1()
{
    check(
        "MacroTemplateValidationTest#lowerRankVariablesCanBroadcastUnderControllingEllipses/1",
        "(import (rnrs)) (define-syntax m (syntax-rules () ((_ fixed (x ...)) '((fixed x) ...)))) (list (m a (1 2)) (m a ()))",
        "write",
        "(((a 1) (a 2)) ())",
    );
}
#[test]
fn java_0903_macrotemplatevalidationtest_lowerrankvariablescanbroadcastundercontrollingellipses_2()
{
    check(
        "MacroTemplateValidationTest#lowerRankVariablesCanBroadcastUnderControllingEllipses/2",
        "(import (rnrs)) (define-syntax m (syntax-rules () ((_ fixed ((x ...) ...) tail) '((fixed x tail) ... ...)))) (m a ((1) () (2)) 9)",
        "write",
        "((a 1 9) (a 2 9))",
    );
}
#[test]
fn java_0904_macrotemplatevalidationtest_ellipsisescapesandshadowedauxiliariesremainlegal_1() {
    check(
        "MacroTemplateValidationTest#ellipsisEscapesAndShadowedAuxiliariesRemainLegal/1",
        "(import (rnrs)) (define-syntax m (syntax-rules () ((_ x) '(... (x ... ...))))) (m a)",
        "write",
        "(a ... ...)",
    );
}
#[test]
fn java_0905_macrotemplatevalidationtest_ellipsisescapesandshadowedauxiliariesremainlegal_2() {
    check(
        "MacroTemplateValidationTest#ellipsisEscapesAndShadowedAuxiliariesRemainLegal/2",
        "(import (rnrs)) (let ((... 1)) (let-syntax ((m (syntax-rules () ((_ ...) ...)))) (m 7)))",
        "write",
        "7",
    );
}
#[test]
fn java_0906_macrotemplatevalidationtest_inconsistentinputlengthsarestillcheckedatmacrouse_1() {
    check(
        "MacroTemplateValidationTest#inconsistentInputLengthsAreStillCheckedAtMacroUse/1",
        "(import (rnrs)) (define-syntax m (syntax-rules () ((_ (x ...) (y ...)) '((x y) ...)))) 'unused",
        "write",
        "unused",
    );
}
#[test]
fn java_0907_macrotemplatevalidationtest_inconsistentinputlengthsarestillcheckedatmacrouse_2() {
    check(
        "MacroTemplateValidationTest#inconsistentInputLengthsAreStillCheckedAtMacroUse/2",
        "(import (rnrs)) (define-syntax m (syntax-rules () ((_ (x ...) (y ...)) '((x y) ...)))) (m (1 2) (3))",
        "error",
        "syntax",
    );
}
#[test]
fn java_0908_macrotemplatevalidationtest_inconsistentinputlengthsarestillcheckedatmacrouse_3() {
    check(
        "MacroTemplateValidationTest#inconsistentInputLengthsAreStillCheckedAtMacroUse/3",
        "(import (rnrs)) (define-syntax m (syntax-rules () ((_ (x ...) (y ...)) '((x y) ...)))) (m (1 2) (3))",
        "error_any",
        "",
    );
}
#[test]
fn java_0909_minmaxcheckingtest_legalnansstillpropagateateveryargumentposition_1() {
    check(
        "MinMaxCheckingTest#legalNaNsStillPropagateAtEveryArgumentPosition/1",
        "(import (rnrs)) (for-all (lambda (f) (and (nan? (f +nan.0)) (nan? (f +nan.0 -inf.0)) (nan? (f -inf.0 +nan.0 +inf.0)) (nan? (f +inf.0 +nan.0)) (nan? (f +nan.0 +nan.0)))) (list min max))",
        "write",
        "#t",
    );
}
#[test]
fn java_0910_minmaxcheckingtest_ordinaryselectionpreservesexactcomparisonandinexactresults_1() {
    check(
        "MinMaxCheckingTest#ordinarySelectionPreservesExactComparisonAndInexactResults/1",
        "(import (rnrs)) (list (min 1/9 1/8) (max 4/3 5/4) (min -inf.0 1 +inf.0) (max -inf.0 1 +inf.0) (min 1 2.0) (max 1 2.0))",
        "write",
        "(1/9 4/3 -inf.0 +inf.0 1.0 2.0)",
    );
}
#[test]
fn java_0911_minmaxcheckingtest_ordinaryselectionpreservesexactcomparisonandinexactresults_2() {
    check(
        "MinMaxCheckingTest#ordinarySelectionPreservesExactComparisonAndInexactResults/2",
        "(import (rnrs)) (and (= (min 9007199254740993 9007199254740992) 9007199254740992) (= (max 9007199254740993 9007199254740992) 9007199254740993))",
        "write",
        "#t",
    );
}
#[test]
fn java_0912_minmaxcheckingtest_signedzerochoiceandarityremainconsistent_1() {
    check(
        "MinMaxCheckingTest#signedZeroChoiceAndArityRemainConsistent/1",
        "(import (rnrs)) (and (eqv? (min -0.0) -0.0) (eqv? (max -0.0) -0.0) (= (min -0.0 0.0) 0.0) (= (max 0.0 -0.0) 0.0))",
        "write",
        "#t",
    );
}
#[test]
fn java_0913_minmaxcheckingtest_caughterrorsdonotinterruptargumentevaluationorpoisonlatercalls_1() {
    check(
        "MinMaxCheckingTest#caughtErrorsDoNotInterruptArgumentEvaluationOrPoisonLaterCalls/1",
        "(import (rnrs)) (define n 0) (define (tick x) (set! n (+ n 1)) x) (define result (guard (c ((assertion-violation? c) 'caught)) (min (tick +nan.0) (tick #f)))) (list result n (max 1 2 3))",
        "write",
        "(caught 2 3)",
    );
}
#[test]
fn java_0914_minmaxcheckingtest_dynamicevaluationandflonumvariantsalsokeepfullchecks_1() {
    check(
        "MinMaxCheckingTest#dynamicEvaluationAndFlonumVariantsAlsoKeepFullChecks/1",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t) (else #f)) (eval '(max +nan.0 #f) (environment '(rnrs))) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0915_mixedarithmeticcontracttest_trueinfinitiesremaindifferentfromeveryfiniteexactoperand_1()
 {
    check(
        "MixedArithmeticContractTest#trueInfinitiesRemainDifferentFromEveryFiniteExactOperand/1",
        "(import (rnrs)) (define h (expt 10 400)) (define t (/ 1 h)) (list (= (+ +inf.0 (- h)) +inf.0) (= (+ -inf.0 h) -inf.0) (= (- +inf.0 h) +inf.0) (= (* t +inf.0) +inf.0) (= (* (- t) +inf.0) -inf.0) (= (/ h +inf.0) 0.0) (= (/ +inf.0 t) +inf.0) (= (/ t 0.0) +inf.0))",
        "write",
        "(#t #t #t #t #t #t #t #t)",
    );
}
#[test]
fn java_0916_mixedarithmeticcontracttest_finitemixedoperationsroundtheresultafterexactscaling_1() {
    check(
        "MixedArithmeticContractTest#finiteMixedOperationsRoundTheResultAfterExactScaling/1",
        "(import (rnrs)) (define h (expt 10 400)) (define t (/ 1 h)) (list (< 0.9e-100 (* t 1e300) 1.1e-100) (< 0.9e100 (* h 1e-300) 1.1e100) (< 0.9e100 (/ h 1e300) 1.1e100) (< 0.9e-100 (/ 1e300 h) 1.1e-100))",
        "write",
        "(#t #t #t #t)",
    );
}
#[test]
fn java_0917_mixedarithmeticcontracttest_mixedcomplexproductsandquotientskeepfinitescaledcomponents_1()
 {
    check(
        "MixedArithmeticContractTest#mixedComplexProductsAndQuotientsKeepFiniteScaledComponents/1",
        "(import (rnrs)) (define z (make-rectangular (expt 10 400) (expt 10 400))) (list (= (* z 0.0) 0) (= (* 0.0 z) 0))",
        "write",
        "(#t #t)",
    );
}
#[test]
fn java_0918_mixedarithmeticcontracttest_mixedcomplexproductsandquotientskeepfinitescaledcomponents_2()
 {
    check(
        "MixedArithmeticContractTest#mixedComplexProductsAndQuotientsKeepFiniteScaledComponents/2",
        "(import (rnrs)) (define h (expt 10 400)) (define z (make-rectangular h h)) (define t (make-rectangular (/ 1 h) (/ 1 h))) (define a (* z 1e-300)) (define b (/ z 1e300)) (define c (* t 1e300)) (list (< 0.9e100 (real-part a) 1.1e100) (< 0.9e100 (imag-part a) 1.1e100) (< 0.9e100 (real-part b) 1.1e100) (< 0.9e100 (imag-part b) 1.1e100) (< 0.9e-100 (real-part c) 1.1e-100) (< 0.9e-100 (imag-part c) 1.1e-100))",
        "write",
        "(#t #t #t #t #t #t)",
    );
}
#[test]
fn java_0919_mixedarithmeticcontracttest_exactcomplexdivisionboundsthepublicresultafterintermediatecancellation_1()
 {
    check(
        "MixedArithmeticContractTest#exactComplexDivisionBoundsThePublicResultAfterIntermediateCancellation/1",
        "(import (rnrs)) (define h (expt 2 40000)) (define z (make-rectangular h h)) (list (= (/ z z) 1) (= (/ z (make-rectangular h (- h))) +i))",
        "write",
        "(#t #t)",
    );
}
#[test]
fn java_0920_mixedarithmeticcontracttest_exactcomplexdivisionboundsthepublicresultafterintermediatecancellation_2()
 {
    check(
        "MixedArithmeticContractTest#exactComplexDivisionBoundsThePublicResultAfterIntermediateCancellation/2",
        "(import (rnrs)) (* (make-rectangular (expt 2 40000) 1) (expt 2 40000))",
        "error_any",
        "",
    );
}
#[test]
fn java_0921_mixedarithmeticcontracttest_exactcomplexdivisionboundsthepublicresultafterintermediatecancellation_3()
 {
    check(
        "MixedArithmeticContractTest#exactComplexDivisionBoundsThePublicResultAfterIntermediateCancellation/3",
        "(import (rnrs)) (* (make-rectangular (expt 2 40000) 1) (expt 2 40000))",
        "error",
        "restriction",
    );
}
#[test]
fn java_0922_mutableobjectcontracttest_pairmutatorspreservealiasesandsupportbothofficialcyclicexamples_1()
 {
    check(
        "MutableObjectContractTest#pairMutatorsPreserveAliasesAndSupportBothOfficialCyclicExamples/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (let* ((p (cons 'a 'b)) (alias p)) (set-car! p 'changed) (set-cdr! p 'tail) (list (eq? p alias) (car alias) (cdr alias)))",
        "write",
        "(#t changed tail)",
    );
}
#[test]
fn java_0923_mutableobjectcontracttest_pairmutatorspreservealiasesandsupportbothofficialcyclicexamples_2()
 {
    check(
        "MutableObjectContractTest#pairMutatorsPreserveAliasesAndSupportBothOfficialCyclicExamples/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (let ((x (list 'a 'b 'c 'a)) (y (list 'a 'b 'c 'a 'b 'c 'a))) (set-cdr! (list-tail x 2) x) (set-cdr! (list-tail y 5) y) (list (equal? x x) (equal? x y) (equal? (list x y 'a) (list y x 'b))))",
        "write",
        "(#t #t #f)",
    );
}
#[test]
fn java_0924_mutableobjectcontracttest_stringmutationusesscalarindicesandcopiesdonotsharecharacterslots_1()
 {
    check(
        "MutableObjectContractTest#stringMutationUsesScalarIndicesAndCopiesDoNotShareCharacterSlots/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (let* ((s (string #\\a #\\x1F600 #\\b)) (copy (string-copy s)) (sub (substring s 1 2))) (string-set! s 1 #\\x10400) (let ((result (list (string-length s) (char->integer (string-ref s 1)) (char->integer (string-ref copy 1)) (string-length sub)))) (string-fill! sub #\\z) (append result (list (char->integer (string-ref sub 0)) (char->integer (string-ref copy 2))))))",
        "write",
        "(3 66560 128512 1 122 98)",
    );
}
#[test]
fn java_0925_mutableobjectcontracttest_stringmutationusesscalarindicesandcopiesdonotsharecharacterslots_2()
 {
    check(
        "MutableObjectContractTest#stringMutationUsesScalarIndicesAndCopiesDoNotShareCharacterSlots/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (let ((empty (make-string 0)) (s (make-string 3 #\\a))) (string-fill! empty #\\x1F600) (string-fill! s #\\x1F600) (list (string-length empty) (string-length s) (for-all (lambda (c) (char=? c #\\x1F600)) (string->list s))))",
        "write",
        "(0 3 #t)",
    );
}
#[test]
fn java_0926_mutableobjectcontracttest_symbolnamesareimmutableandexplicitcopiesremainmutable_3() {
    check(
        "MutableObjectContractTest#symbolNamesAreImmutableAndExplicitCopiesRemainMutable/3",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (let* ((s (symbol->string 'constant)) (copy (string-copy s))) (string-set! copy 0 #\\b) (list 'constant (string->symbol s) (string->symbol copy)))",
        "write",
        "(constant constant bonstant)",
    );
}
#[test]
fn java_0927_mutableobjectcontracttest_invalidmutatordomainsaritiesandimmutableobjectchecksareconsistent_1()
 {
    check(
        "MutableObjectContractTest#invalidMutatorDomainsAritiesAndImmutableObjectChecksAreConsistent/1 [输入 1]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (set-car! #f 1) #f)",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#invalidMutatorDomainsAritiesAndImmutableObjectChecksAreConsistent/1 [输入 2]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (set-cdr! '() 1) #f)",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#invalidMutatorDomainsAritiesAndImmutableObjectChecksAreConsistent/1 [输入 3]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (set-car! (list 1)) #f)",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#invalidMutatorDomainsAritiesAndImmutableObjectChecksAreConsistent/1 [输入 4]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (set-cdr! (list 1) 2 3) #f)",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#invalidMutatorDomainsAritiesAndImmutableObjectChecksAreConsistent/1 [输入 5]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (string-set! #f 0 #\\a) #f)",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#invalidMutatorDomainsAritiesAndImmutableObjectChecksAreConsistent/1 [输入 6]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (string-set! (make-string 1) -1 #\\a) #f)",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#invalidMutatorDomainsAritiesAndImmutableObjectChecksAreConsistent/1 [输入 7]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (string-set! (make-string 1) 1 #\\a) #f)",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#invalidMutatorDomainsAritiesAndImmutableObjectChecksAreConsistent/1 [输入 8]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (string-set! (make-string 1) 0.0 #\\a) #f)",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#invalidMutatorDomainsAritiesAndImmutableObjectChecksAreConsistent/1 [输入 9]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (string-set! (make-string 1) 0 'a) #f)",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#invalidMutatorDomainsAritiesAndImmutableObjectChecksAreConsistent/1 [输入 10]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (string-set! (make-string 1) 0) #f)",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#invalidMutatorDomainsAritiesAndImmutableObjectChecksAreConsistent/1 [输入 11]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (string-fill! #f #\\a) #f)",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#invalidMutatorDomainsAritiesAndImmutableObjectChecksAreConsistent/1 [输入 12]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (string-fill! (make-string 1) 'a) #f)",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#invalidMutatorDomainsAritiesAndImmutableObjectChecksAreConsistent/1 [输入 13]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (string-fill! (make-string 1)) #f)",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#invalidMutatorDomainsAritiesAndImmutableObjectChecksAreConsistent/1 [输入 14]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (string-fill! (make-string 1) #\\a 0) #f)",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#invalidMutatorDomainsAritiesAndImmutableObjectChecksAreConsistent/1 [输入 15]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (set-car! '(a) 1) #f)",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#invalidMutatorDomainsAritiesAndImmutableObjectChecksAreConsistent/1 [输入 16]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (set-cdr! '(a) 1) #f)",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#invalidMutatorDomainsAritiesAndImmutableObjectChecksAreConsistent/1 [输入 17]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (string-set! \"a\" 0 #\\b) #f)",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#invalidMutatorDomainsAritiesAndImmutableObjectChecksAreConsistent/1 [输入 18]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (string-fill! \"a\" #\\b) #f)",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#invalidMutatorDomainsAritiesAndImmutableObjectChecksAreConsistent/1 [输入 19]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((assertion-violation? c) #t)) (string-set! (symbol->string 'constant) 0 #\\b) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_0928_mutableobjectcontracttest_explicitlibraryrenamingandthereportenvironmentretainmutationsemantics_1()
 {
    check(
        "MutableObjectContractTest#explicitLibraryRenamingAndTheReportEnvironmentRetainMutationSemantics/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (eval '(let* ((p (list 'a 'b)) (alias p) (s (string #\\a #\\b))) (set-car! p 'x) (set-cdr! p 'tail) (string-set! s 1 #\\x1F600) (list (eq? alias p) (car alias) (cdr alias) (string-length s) (char->integer (string-ref s 1)))) (scheme-report-environment 5))",
        "write",
        "(#t x tail 2 128512)",
    );
}
#[test]
fn java_0929_mutableobjectcontracttest_explicitlibraryrenamingandthereportenvironmentretainmutationsemantics_2()
 {
    check(
        "MutableObjectContractTest#explicitLibraryRenamingAndTheReportEnvironmentRetainMutationSemantics/2",
        "(import (rnrs) (prefix (rnrs mutable-pairs) p:) (prefix (rnrs mutable-strings) s:)) (let ((p (list 1)) (s (make-string 1))) (p:set-car! p 42) (s:string-fill! s #\\x1F600) (list (car p) (char->integer (string-ref s 0))))",
        "write",
        "(42 128512)",
    );
}
#[test]
fn java_0930_mutableobjectcontracttest_explicitlibraryrenamingandthereportenvironmentretainmutationsemantics_3()
 {
    check(
        "MutableObjectContractTest#explicitLibraryRenamingAndTheReportEnvironmentRetainMutationSemantics/3 [输入 1]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((syntax-violation? c) #t)) (eval 'set-car! (environment '(rnrs))))",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#explicitLibraryRenamingAndTheReportEnvironmentRetainMutationSemantics/3 [输入 2]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((syntax-violation? c) #t)) (eval 'set-cdr! (environment '(rnrs))))",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#explicitLibraryRenamingAndTheReportEnvironmentRetainMutationSemantics/3 [输入 3]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((syntax-violation? c) #t)) (eval 'string-set! (environment '(rnrs))))",
        "write",
        "#t",
    );
    check(
        "MutableObjectContractTest#explicitLibraryRenamingAndTheReportEnvironmentRetainMutationSemantics/3 [输入 4]",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings) (rnrs eval) (rnrs r5rs)) (guard (c ((syntax-violation? c) #t)) (eval 'string-fill! (environment '(rnrs))))",
        "write",
        "#t",
    );
}
#[test]
fn java_0931_nativelibrarytest_hostsareexplicitandneverleakintodefaultstandardorotherengineenvironments_3()
 {
    check(
        "NativeLibraryTest#hostsAreExplicitAndNeverLeakIntoDefaultStandardOrOtherEngineEnvironments/3",
        "(import (parrot test)) (answer)",
        "error_any",
        "",
    );
}
#[test]
fn java_0932_nativelibrarytest_recursivehostevaluationisrejectedandthethreadguardisalwaysreleased_4()
 {
    check(
        "NativeLibraryTest#recursiveHostEvaluationIsRejectedAndTheThreadGuardIsAlwaysReleased/4",
        "42",
        "write",
        "42",
    );
}
#[test]
fn java_0933_numericlibrarytest_exactcomparisondoesnotroundtodoubleorlosetinysigns_1() {
    check(
        "NumericLibraryTest#exactComparisonDoesNotRoundToDoubleOrLoseTinySigns/1",
        "(list (= 9007199254740993 9007199254740992.0) (> 9007199254740993 9007199254740992.0) (= +nan.0 +nan.0))",
        "write",
        "(#f #t #f)",
    );
}
#[test]
fn java_0934_numericlibrarytest_exactcomparisondoesnotroundtodoubleorlosetinysigns_2() {
    check(
        "NumericLibraryTest#exactComparisonDoesNotRoundToDoubleOrLoseTinySigns/2",
        "(define x (/ 1 (expt 10 1000))) (list (positive? x) (zero? x) (< x (* x 2)) (= x (* x 2)))",
        "write",
        "(#t #f #t #f)",
    );
}
#[test]
fn java_0935_numericlibrarytest_exactcomparisondoesnotroundtodoubleorlosetinysigns_3() {
    check(
        "NumericLibraryTest#exactComparisonDoesNotRoundToDoubleOrLoseTinySigns/3",
        "(inexact (/ (+ (expt 10 1000) 1) (expt 10 1000)))",
        "write",
        "1.0",
    );
}
#[test]
fn java_0936_numericlibrarytest_exactcomparisondoesnotroundtodoubleorlosetinysigns_4() {
    check(
        "NumericLibraryTest#exactComparisonDoesNotRoundToDoubleOrLoseTinySigns/4",
        "(= -0.0 0.0)",
        "write",
        "#t",
    );
}
#[test]
fn java_0937_numericlibrarytest_exactcomparisondoesnotroundtodoubleorlosetinysigns_5() {
    check(
        "NumericLibraryTest#exactComparisonDoesNotRoundToDoubleOrLoseTinySigns/5",
        "(eqv? -0.0 0.0)",
        "write",
        "#f",
    );
}
#[test]
fn java_0938_numericlibrarytest_conversionusesexactbinaryrepresentation_1() {
    check(
        "NumericLibraryTest#conversionUsesExactBinaryRepresentation/1",
        "(exact 0.1)",
        "write",
        "3602879701896397/36028797018963968",
    );
}
#[test]
fn java_0939_numericlibrarytest_conversionusesexactbinaryrepresentation_2() {
    check(
        "NumericLibraryTest#conversionUsesExactBinaryRepresentation/2",
        "(list (exact 0.125) (inexact 1/8))",
        "write",
        "(1/8 0.125)",
    );
}
#[test]
fn java_0940_numericlibrarytest_conversionusesexactbinaryrepresentation_3() {
    check(
        "NumericLibraryTest#conversionUsesExactBinaryRepresentation/3",
        "(list (odd? 3.0) (even? 4.0))",
        "write",
        "(#t #t)",
    );
}
#[test]
fn java_0941_numericlibrarytest_conversionusesexactbinaryrepresentation_4() {
    check(
        "NumericLibraryTest#conversionUsesExactBinaryRepresentation/4",
        "(guard (c ((assertion-violation? c) #t)) (exact +inf.0))",
        "write",
        "#t",
    );
}
#[test]
fn java_0942_numericlibrarytest_rationalizefindsthesimplestrationalintheexactinterval_1() {
    check(
        "NumericLibraryTest#rationalizeFindsTheSimplestRationalInTheExactInterval/1",
        "(list (rationalize 3/10 1/10) (rationalize -3/10 -1/10) (rationalize 3/10 0) (rationalize 1/10 1/5) (rationalize 0.3 1/10) (rationalize 3 +inf.0))",
        "write",
        "(1/3 -1/3 3/10 0 0.3333333333333333 0.0)",
    );
}
#[test]
fn java_0943_numericlibrarytest_rationalizefindsthesimplestrationalintheexactinterval_2() {
    check(
        "NumericLibraryTest#rationalizeFindsTheSimplestRationalInTheExactInterval/2",
        "(= (rationalize (/ 1 (expt 10 1000)) 0) (/ 1 (expt 10 1000)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0944_numericlibrarytest_rationalizefindsthesimplestrationalintheexactinterval_3() {
    check(
        "NumericLibraryTest#rationalizeFindsTheSimplestRationalInTheExactInterval/3",
        "(rationalize 3141592653589793/1000000000000000 1/1000000)",
        "write",
        "355/113",
    );
}
#[test]
fn java_0945_numericlibrarytest_roundingusesexactrationalsandtiestoeven_1() {
    check(
        "NumericLibraryTest#roundingUsesExactRationalsAndTiesToEven/1",
        "(list (floor -3/2) (ceiling -3/2) (truncate -3/2) (round -3/2) (round 5/2) (round -5/2) (round 7/2))",
        "write",
        "(-2 -1 -1 -2 2 -2 4)",
    );
}
#[test]
fn java_0946_numericlibrarytest_roundingusesexactrationalsandtiestoeven_2() {
    check(
        "NumericLibraryTest#roundingUsesExactRationalsAndTiesToEven/2",
        "(list (max 1 2.0) (min 1/9 1/8) (sqrt 16/81))",
        "write",
        "(2.0 1/9 4/9)",
    );
}
#[test]
fn java_0947_numericlibrarytest_euclideanandbalanceddivisionhavecorrectremainderranges_1() {
    check(
        "NumericLibraryTest#euclideanAndBalancedDivisionHaveCorrectRemainderRanges/1",
        "(list (div -7 3) (mod -7 3) (div -7 -3) (mod -7 -3) (div0 -7 3) (mod0 -7 3) (div0 -7 -3) (mod0 -7 -3))",
        "write",
        "(-3 2 3 2 -2 -1 2 -1)",
    );
}
#[test]
fn java_0948_numericlibrarytest_euclideanandbalanceddivisionhavecorrectremainderranges_2() {
    check(
        "NumericLibraryTest#euclideanAndBalancedDivisionHaveCorrectRemainderRanges/2",
        "(call-with-values (lambda () (div0-and-mod0 2 4)) list)",
        "write",
        "(1 -2)",
    );
}
#[test]
fn java_0949_numericlibrarytest_euclideanandbalanceddivisionhavecorrectremainderranges_3() {
    check(
        "NumericLibraryTest#euclideanAndBalancedDivisionHaveCorrectRemainderRanges/3",
        "(call-with-values (lambda () (div-and-mod 1 3)) (lambda (q r) (list q (+ r 1))))",
        "write",
        "(0 2)",
    );
}
#[test]
fn java_0950_numericlibrarytest_euclideanandbalanceddivisionhavecorrectremainderranges_4() {
    check(
        "NumericLibraryTest#euclideanAndBalancedDivisionHaveCorrectRemainderRanges/4",
        "(call-with-values (lambda () (exact-integer-sqrt 10)) list)",
        "write",
        "(3 1)",
    );
}
#[test]
fn java_0951_numericlibrarytest_euclideanandbalanceddivisionhavecorrectremainderranges_5() {
    check(
        "NumericLibraryTest#euclideanAndBalancedDivisionHaveCorrectRemainderRanges/5",
        "(expt 2 -10)",
        "write",
        "1/1024",
    );
}
#[test]
fn java_0952_numericlibrarytest_arbitraryprecisionbitfieldsfollowtwoscomplementsemantics_1() {
    check(
        "NumericLibraryTest#arbitraryPrecisionBitFieldsFollowTwosComplementSemantics/1",
        "(list (bitwise-and) (bitwise-ior) (bitwise-ior 3 4) (bitwise-if 3 3 0) (bitwise-bit-count -8) (bitwise-length -9) (bitwise-first-bit-set 0))",
        "write",
        "(-1 0 7 3 -4 4 -1)",
    );
}
#[test]
fn java_0953_numericlibrarytest_arbitraryprecisionbitfieldsfollowtwoscomplementsemantics_2() {
    check(
        "NumericLibraryTest#arbitraryPrecisionBitFieldsFollowTwosComplementSemantics/2",
        "(list (bitwise-bit-field #b11010 2 5) (bitwise-copy-bit-field 0 0 3 5) (bitwise-rotate-bit-field #b1001 0 4 1) (bitwise-reverse-bit-field #b0011 0 4) (bitwise-arithmetic-shift -8 -2))",
        "write",
        "(6 5 3 12 -2)",
    );
}
#[test]
fn java_0954_numericlibrarytest_arbitraryprecisionbitfieldsfollowtwoscomplementsemantics_3() {
    check(
        "NumericLibraryTest#arbitraryPrecisionBitFieldsFollowTwosComplementSemantics/3",
        "(bitwise-bit-set? -1 1000)",
        "write",
        "#t",
    );
}
#[test]
fn java_0955_numericlibrarytest_complexresultsuseprincipalvaluesandkeepexactsquareroots_1() {
    check(
        "NumericLibraryTest#complexResultsUsePrincipalValuesAndKeepExactSquareRoots/1",
        "(sqrt -1)",
        "write",
        "0+1i",
    );
}
#[test]
fn java_0956_numericlibrarytest_complexresultsuseprincipalvaluesandkeepexactsquareroots_2() {
    check(
        "NumericLibraryTest#complexResultsUsePrincipalValuesAndKeepExactSquareRoots/2",
        "(< 3.14 (imag-part (log -1)) 3.15)",
        "write",
        "#t",
    );
}
#[test]
fn java_0957_numericlibrarytest_complexresultsuseprincipalvaluesandkeepexactsquareroots_3() {
    check(
        "NumericLibraryTest#complexResultsUsePrincipalValuesAndKeepExactSquareRoots/3",
        "(= (expt (sqrt (/ -1 (expt 10 1000))) 2) (/ -1 (expt 10 1000)))",
        "write",
        "#t",
    );
}
#[test]
fn java_0958_numericlibrarytest_complexresultsuseprincipalvaluesandkeepexactsquareroots_4() {
    check(
        "NumericLibraryTest#complexResultsUsePrincipalValuesAndKeepExactSquareRoots/4",
        "(< (magnitude (- (expt -1 1/2) +i)) 1e-12)",
        "write",
        "#t",
    );
}
#[test]
fn java_0959_numericlibrarytest_complexresultsuseprincipalvaluesandkeepexactsquareroots_5() {
    check(
        "NumericLibraryTest#complexResultsUsePrincipalValuesAndKeepExactSquareRoots/5",
        "(list (gcd 32.0 -36) (lcm 4.0 9) (numerator 0.75) (denominator 0.75))",
        "write",
        "(4.0 36.0 3.0 4.0)",
    );
}
#[test]
fn java_0960_numericrepresentationtest_inexactintegerandfractionsyntaxretainsnegativezero_2() {
    check(
        "NumericRepresentationTest#inexactIntegerAndFractionSyntaxRetainsNegativeZero/2 [输入 1]",
        "(import (rnrs)) (string->number \"#i-0\")",
        "write",
        "-0.0",
    );
    check(
        "NumericRepresentationTest#inexactIntegerAndFractionSyntaxRetainsNegativeZero/2 [输入 2]",
        "(import (rnrs)) (string->number \"#i-00\")",
        "write",
        "-0.0",
    );
    check(
        "NumericRepresentationTest#inexactIntegerAndFractionSyntaxRetainsNegativeZero/2 [输入 3]",
        "(import (rnrs)) (string->number \"#i-0/1\")",
        "write",
        "-0.0",
    );
    check(
        "NumericRepresentationTest#inexactIntegerAndFractionSyntaxRetainsNegativeZero/2 [输入 4]",
        "(import (rnrs)) (string->number \"#i#b-0\")",
        "write",
        "-0.0",
    );
    check(
        "NumericRepresentationTest#inexactIntegerAndFractionSyntaxRetainsNegativeZero/2 [输入 5]",
        "(import (rnrs)) (string->number \"#i#b-00\")",
        "write",
        "-0.0",
    );
    check(
        "NumericRepresentationTest#inexactIntegerAndFractionSyntaxRetainsNegativeZero/2 [输入 6]",
        "(import (rnrs)) (string->number \"#i#b-0/1\")",
        "write",
        "-0.0",
    );
    check(
        "NumericRepresentationTest#inexactIntegerAndFractionSyntaxRetainsNegativeZero/2 [输入 7]",
        "(import (rnrs)) (string->number \"#i#o-0\")",
        "write",
        "-0.0",
    );
    check(
        "NumericRepresentationTest#inexactIntegerAndFractionSyntaxRetainsNegativeZero/2 [输入 8]",
        "(import (rnrs)) (string->number \"#i#o-00\")",
        "write",
        "-0.0",
    );
    check(
        "NumericRepresentationTest#inexactIntegerAndFractionSyntaxRetainsNegativeZero/2 [输入 9]",
        "(import (rnrs)) (string->number \"#i#o-0/1\")",
        "write",
        "-0.0",
    );
    check(
        "NumericRepresentationTest#inexactIntegerAndFractionSyntaxRetainsNegativeZero/2 [输入 10]",
        "(import (rnrs)) (string->number \"#i#d-0\")",
        "write",
        "-0.0",
    );
    check(
        "NumericRepresentationTest#inexactIntegerAndFractionSyntaxRetainsNegativeZero/2 [输入 11]",
        "(import (rnrs)) (string->number \"#i#d-00\")",
        "write",
        "-0.0",
    );
    check(
        "NumericRepresentationTest#inexactIntegerAndFractionSyntaxRetainsNegativeZero/2 [输入 12]",
        "(import (rnrs)) (string->number \"#i#d-0/1\")",
        "write",
        "-0.0",
    );
    check(
        "NumericRepresentationTest#inexactIntegerAndFractionSyntaxRetainsNegativeZero/2 [输入 13]",
        "(import (rnrs)) (string->number \"#i#x-0\")",
        "write",
        "-0.0",
    );
    check(
        "NumericRepresentationTest#inexactIntegerAndFractionSyntaxRetainsNegativeZero/2 [输入 14]",
        "(import (rnrs)) (string->number \"#i#x-00\")",
        "write",
        "-0.0",
    );
    check(
        "NumericRepresentationTest#inexactIntegerAndFractionSyntaxRetainsNegativeZero/2 [输入 15]",
        "(import (rnrs)) (string->number \"#i#x-0/1\")",
        "write",
        "-0.0",
    );
}
#[test]
fn java_0961_numericrepresentationtest_exactpolarsyntaxneversilentlyproducesaninexactresult_4() {
    check(
        "NumericRepresentationTest#exactPolarSyntaxNeverSilentlyProducesAnInexactResult/4 [输入 1]",
        "(import (rnrs)) (string->number \"#e0@1\")",
        "write",
        "0",
    );
    check(
        "NumericRepresentationTest#exactPolarSyntaxNeverSilentlyProducesAnInexactResult/4 [输入 2]",
        "(import (rnrs)) (string->number \"#e0.0@-1\")",
        "write",
        "0",
    );
}
#[test]
fn java_0962_numericrepresentationtest_exactpolarsyntaxneversilentlyproducesaninexactresult_5() {
    check(
        "NumericRepresentationTest#exactPolarSyntaxNeverSilentlyProducesAnInexactResult/5",
        "(import (rnrs)) (string->number \"#e1.5@0\")",
        "write",
        "3/2",
    );
}
#[test]
fn java_0963_patternbindingidentitytest_patternbindingscaptureequivalenttemplatereferencesineverytransformerpath_1()
 {
    check(
        "PatternBindingIdentityTest#patternBindingsCaptureEquivalentTemplateReferencesInEveryTransformerPath/1",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((a #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p a) (q #'x)) #'(... (syntax-case '42 () (p (syntax->datum #'q)))))))))) (build))",
        "write",
        "42",
    );
}
#[test]
fn java_0964_patternbindingidentitytest_patternbindingscaptureequivalenttemplatereferencesineverytransformerpath_2()
 {
    check(
        "PatternBindingIdentityTest#patternBindingsCaptureEquivalentTemplateReferencesInEveryTransformerPath/2",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((a #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p a) (q #'x)) #'(... (with-syntax ((p #'42)) (syntax->datum #'q))))))))) (build))",
        "write",
        "42",
    );
}
#[test]
fn java_0965_patternbindingidentitytest_repeatedequivalentreferencesretainemptyandnesteddimensions_1()
 {
    check(
        "PatternBindingIdentityTest#repeatedEquivalentReferencesRetainEmptyAndNestedDimensions/1",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((a #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p a) (q #'x)) #'(... (syntax-case #'(1 2 3) () ((p ...) (syntax->datum #'#(q ...))))))))))) (build))",
        "write",
        "#(1 2 3)",
    );
}
#[test]
fn java_0966_patternbindingidentitytest_repeatedequivalentreferencesretainemptyandnesteddimensions_2()
 {
    check(
        "PatternBindingIdentityTest#repeatedEquivalentReferencesRetainEmptyAndNestedDimensions/2",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((a #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p a) (q #'x)) #'(... (list (syntax-case #'() () ((p ...) (syntax->datum #'(q ...)))) (syntax-case #'((1 2) () (3)) () (((p ...) ...) (syntax->datum #'((q ...) ...)))))))))))) (build))",
        "write",
        "(() ((1 2) () (3)))",
    );
}
#[test]
fn java_0967_patternbindingidentitytest_ordinaryandsyntaxbindingscanshadowthepatternregion_1() {
    check(
        "PatternBindingIdentityTest#ordinaryAndSyntaxBindingsCanShadowThePatternRegion/1",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((a #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p a) (q #'x)) #'(... (syntax-case '42 () (p (list (let ((q 7)) q) (let-syntax ((q (identifier-syntax 8))) (syntax->datum #'q)))))))))))) (build))",
        "write",
        "(7 x)",
    );
}
#[test]
fn java_0968_patternbindingidentitytest_ordinaryandsyntaxbindingscanshadowthepatternregion_2() {
    check(
        "PatternBindingIdentityTest#ordinaryAndSyntaxBindingsCanShadowThePatternRegion/2",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((a #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p a) (q #'x)) #'(... (syntax-case '42 () (p (let-syntax ((q (identifier-syntax 8))) (list (syntax->datum #'q) q))))))))))) (build))",
        "write",
        "(x 8)",
    );
}
#[test]
fn java_0969_patternbindingidentitytest_equivalentpatternreferencescannotbeusedasordinaryvariables_1()
 {
    check(
        "PatternBindingIdentityTest#equivalentPatternReferencesCannotBeUsedAsOrdinaryVariables/1",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((a #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p a) (q #'x)) #'(... (syntax-case '42 () (p q))))))))) (build))",
        "error_any",
        "",
    );
}
#[test]
fn java_0970_patternbindingidentitytest_equivalentpatternreferencescannotbeusedasordinaryvariables_2()
 {
    check(
        "PatternBindingIdentityTest#equivalentPatternReferencesCannotBeUsedAsOrdinaryVariables/2",
        "(import (rnrs) (rnrs eval)) (let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((a #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p a) (q #'x)) #'(... (syntax-case '42 () (p q))))))))) (build))",
        "error",
        "compile",
    );
}
#[test]
fn java_0971_patternbindingidentitytest_samenamedvariableswithdifferentmarksremainindependent_1() {
    check(
        "PatternBindingIdentityTest#sameNamedVariablesWithDifferentMarksRemainIndependent/1",
        "(import (rnrs) (rnrs eval)) (let-syntax ((build (syntax-rules () ((_ p) (syntax-case '(1 2) () ((p x) (list #'p #'x))))))) (build x))",
        "write",
        "(1 2)",
    );
}
#[test]
fn java_0972_patternbindingidentitytest_aliasbindingsandnestedpatternskeeptheirowndepths_3() {
    check(
        "PatternBindingIdentityTest#aliasBindingsAndNestedPatternsKeepTheirOwnDepths/3",
        "(import (rnrs) (rnrs eval)) (let-syntax ((x (identifier-syntax 1))) (let ((a #'x)) (let-syntax ((x (identifier-syntax 2))) (list (bound-identifier=? a #'x) (free-identifier=? a #'x)))))",
        "write",
        "(#t #f)",
    );
}
#[test]
fn java_0973_porttest_stringportscountscalarsandlookaheaddoesnotconsume_1() {
    check(
        "PortTest#stringPortsCountScalarsAndLookaheadDoesNotConsume/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define p (open-string-input-port \"\\x1f600;A\")) (list (port-position p) (lookahead-char p) (get-char p) (port-position p) (read-char p) (port-position p) (eof-object? (peek-char p)) (port-eof? p))",
        "write",
        "(0 #\\x1f600 #\\x1f600 1 #\\x41 2 #t #t)",
    );
}
#[test]
fn java_0974_porttest_stringportscountscalarsandlookaheaddoesnotconsume_2() {
    check(
        "PortTest#stringPortsCountScalarsAndLookaheadDoesNotConsume/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define p (open-string-input-port \"A\\x1f600;\")) (set-port-position! p 1) (get-char p)",
        "write",
        "#\\x1f600",
    );
}
#[test]
fn java_0975_porttest_datumreadsconsumeexactlyonedatumandsharecharacterposition_1() {
    check(
        "PortTest#datumReadsConsumeExactlyOneDatumAndShareCharacterPosition/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define p (open-string-input-port \"#;ignored (a . b) #(1 2) 3+4i #|done|#\")) (list (read p) (get-char p) (get-datum p) (read p) (eof-object? (get-datum p)))",
        "write",
        "((a . b) #\\x20 #(1 2) 3+4i #t)",
    );
}
#[test]
fn java_0976_porttest_datumreadsconsumeexactlyonedatumandsharecharacterposition_2() {
    check(
        "PortTest#datumReadsConsumeExactlyOneDatumAndShareCharacterPosition/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define p (open-string-input-port \"12 34\")) (list (get-datum p) (get-datum p))",
        "write",
        "(12 34)",
    );
}
#[test]
fn java_0977_porttest_readdataaremutablewhilequoteddataremainimmutable_1() {
    check(
        "PortTest#readDataAreMutableWhileQuotedDataRemainImmutable/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define p (open-string-input-port \"(1 . 2)\")) (define x (read p)) (set-car! x 9) x",
        "write",
        "(9 . 2)",
    );
}
#[test]
fn java_0978_porttest_readdataaremutablewhilequoteddataremainimmutable_2() {
    check(
        "PortTest#readDataAreMutableWhileQuotedDataRemainImmutable/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define x (get-datum (open-string-input-port \"#(#vu8(1) \\\"a\\\")\"))) (bytevector-u8-set! (vector-ref x 0) 0 9) (string-set! (vector-ref x 1) 0 #\\z) x",
        "write",
        "#(#vu8(9) \"z\")",
    );
}
#[test]
fn java_0979_porttest_readdataaremutablewhilequoteddataremainimmutable_3() {
    check(
        "PortTest#readDataAreMutableWhileQuotedDataRemainImmutable/3",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (set-car! '(1) 9)",
        "error",
        "assertion",
    );
}
#[test]
fn java_0980_porttest_malformeddatumraiseslexicalconditionwithinthevm_1() {
    check(
        "PortTest#malformedDatumRaisesLexicalConditionWithinTheVm/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (guard (c ((lexical-violation? c) #t)) (read (open-string-input-port \"(\")))",
        "write",
        "#t",
    );
}
#[test]
fn java_0981_porttest_malformeddatumraiseslexicalconditionwithinthevm_2() {
    check(
        "PortTest#malformedDatumRaisesLexicalConditionWithinTheVm/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (guard (c ((lexical-violation? c) #t)) (read (open-string-input-port \"#;\")))",
        "write",
        "#t",
    );
}
#[test]
fn java_0982_porttest_malformeddatumraiseslexicalconditionwithinthevm_3() {
    check(
        "PortTest#malformedDatumRaisesLexicalConditionWithinTheVm/3",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define p (open-string-input-port \"(\")) (guard (c ((lexical-violation? c) (list (i/o-read-error? c) (i/o-error? c) (eq? p (i/o-error-port c))))) (get-datum p))",
        "write",
        "(#t #t #t)",
    );
}
#[test]
fn java_0983_porttest_extractionclearscontentsandresetspositionincludingafterclose_1() {
    check(
        "PortTest#extractionClearsContentsAndResetsPositionIncludingAfterClose/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (let-values (((p extract) (open-string-output-port))) (put-string p \"abc\") (set-port-position! p 1) (put-char p #\\Z) (let ((first (extract))) (list first (port-position p) (extract) (begin (display \"new\" p) (close-port p) (extract)))))",
        "write",
        "(\"aZc\" 0 \"\" \"new\")",
    );
}
#[test]
fn java_0984_porttest_extractionclearscontentsandresetspositionincludingafterclose_2() {
    check(
        "PortTest#extractionClearsContentsAndResetsPositionIncludingAfterClose/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (let-values (((p extract) (open-string-output-port))) (close-port p) (put-char p #\\a))",
        "error",
        "assertion",
    );
}
#[test]
fn java_0985_porttest_bytevectorportsreadwriteslicesandpartialbuffers_1() {
    check(
        "PortTest#bytevectorPortsReadWriteSlicesAndPartialBuffers/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (let-values (((p extract) (open-bytevector-output-port))) (put-bytevector p #vu8(1 2 3 4) 1 2) (put-u8 p 255) (list (extract) (extract)))",
        "write",
        "(#vu8(2 3 255) #vu8())",
    );
}
#[test]
fn java_0986_porttest_bytevectorportsreadwriteslicesandpartialbuffers_2() {
    check(
        "PortTest#bytevectorPortsReadWriteSlicesAndPartialBuffers/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define p (open-bytevector-input-port #vu8(2 3))) (define b (make-bytevector 4 0)) (list (get-bytevector-n! p b 1 3) b (eof-object? (get-bytevector-n! p b 0 1)) (get-bytevector-n! p b 0 0) (get-bytevector-n p 0))",
        "write",
        "(2 #vu8(0 2 3 0) #t 0 #vu8())",
    );
}
#[test]
fn java_0987_porttest_stringbuffersandlineshandleemptyandpartialreads_1() {
    check(
        "PortTest#stringBuffersAndLinesHandleEmptyAndPartialReads/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define p (open-string-input-port \"AB\")) (define target (make-string 4 #\\.)) (list (get-string-n! p target 1 3) target (eof-object? (get-string-n! p target 0 1)) (get-string-n! p target 0 0) (get-string-n p 0))",
        "write",
        "(2 \".AB.\" #t 0 \"\")",
    );
}
#[test]
fn java_0988_porttest_stringbuffersandlineshandleemptyandpartialreads_2() {
    check(
        "PortTest#stringBuffersAndLinesHandleEmptyAndPartialReads/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define p (open-string-input-port \"\\na\\nlast\")) (list (get-line p) (get-line p) (get-line p) (eof-object? (get-line p)))",
        "write",
        "(\"\" \"a\" \"last\" #t)",
    );
}
#[test]
fn java_0989_porttest_invaliddirectionsrangesandimmutablebuffersfailbeforeconsumption_1() {
    check(
        "PortTest#invalidDirectionsRangesAndImmutableBuffersFailBeforeConsumption/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (get-u8 (open-string-input-port \"a\"))",
        "error",
        "assertion",
    );
}
#[test]
fn java_0990_porttest_invaliddirectionsrangesandimmutablebuffersfailbeforeconsumption_2() {
    check(
        "PortTest#invalidDirectionsRangesAndImmutableBuffersFailBeforeConsumption/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (put-char (open-string-input-port \"a\") #\\b)",
        "error",
        "assertion",
    );
}
#[test]
fn java_0991_porttest_invaliddirectionsrangesandimmutablebuffersfailbeforeconsumption_3() {
    check(
        "PortTest#invalidDirectionsRangesAndImmutableBuffersFailBeforeConsumption/3",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (get-string-n! (open-string-input-port \"a\") \"x\" 0 0)",
        "error",
        "assertion",
    );
}
#[test]
fn java_0992_porttest_invaliddirectionsrangesandimmutablebuffersfailbeforeconsumption_4() {
    check(
        "PortTest#invalidDirectionsRangesAndImmutableBuffersFailBeforeConsumption/4",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (get-bytevector-n! (open-bytevector-input-port #vu8(1)) #vu8(0) 0 0)",
        "error",
        "assertion",
    );
}
#[test]
fn java_0993_porttest_invaliddirectionsrangesandimmutablebuffersfailbeforeconsumption_5() {
    check(
        "PortTest#invalidDirectionsRangesAndImmutableBuffersFailBeforeConsumption/5",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define p (open-bytevector-input-port #vu8(1))) (guard (c ((assertion-violation? c) #t)) (get-bytevector-n! p (make-bytevector 1) 2 0)) (list (get-u8 p) (eof-object? (get-u8 p)))",
        "write",
        "(1 #t)",
    );
}
#[test]
fn java_0994_porttest_invaliddirectionsrangesandimmutablebuffersfailbeforeconsumption_6() {
    check(
        "PortTest#invalidDirectionsRangesAndImmutableBuffersFailBeforeConsumption/6",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define p (open-string-input-port \"a\")) (guard (c ((i/o-invalid-position-error? c) (list (eq? (i/o-error-port c) p) (i/o-error-position c) (i/o-error? c)))) (set-port-position! p 9))",
        "write",
        "(#t 9 #t)",
    );
}
#[test]
fn java_0995_porttest_invaliddirectionsrangesandimmutablebuffersfailbeforeconsumption_7() {
    check(
        "PortTest#invalidDirectionsRangesAndImmutableBuffersFailBeforeConsumption/7",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define p (open-string-input-port \"a\")) (guard (c ((i/o-invalid-position-error? c) (i/o-error-position c))) (set-port-position! p 1000000000000000000000000000000))",
        "write",
        "1000000000000000000000000000000",
    );
}
#[test]
fn java_0996_porttest_transcodersroundtriputf8andutf16withbomandscalarcharacters_1() {
    check(
        "PortTest#transcodersRoundTripUtf8AndUtf16WithBomAndScalarCharacters/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (string->bytevector \"A\\x1f600;\" (make-transcoder (utf-16-codec) (eol-style none)))",
        "write",
        "#vu8(254 255 0 65 216 61 222 0)",
    );
}
#[test]
fn java_0997_porttest_transcodersroundtriputf8andutf16withbomandscalarcharacters_2() {
    check(
        "PortTest#transcodersRoundTripUtf8AndUtf16WithBomAndScalarCharacters/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (bytevector->string #vu8(255 254 65 0 61 216 0 222) (make-transcoder (utf-16-codec)))",
        "write",
        "\"A😀\"",
    );
}
#[test]
fn java_0998_porttest_eolnormalizationcoversallstandardinputandoutputsequences_1() {
    check(
        "PortTest#eolNormalizationCoversAllStandardInputAndOutputSequences/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (bytevector->string (string->utf8 \"a\\r\\nb\\r\\x85;c\\rd\\x85;e\\x2028;f\\ng\") (native-transcoder))",
        "write",
        "\"a\\nb\\nc\\nd\\ne\\nf\\ng\"",
    );
}
#[test]
fn java_0999_porttest_eolnormalizationcoversallstandardinputandoutputsequences_2() {
    check(
        "PortTest#eolNormalizationCoversAllStandardInputAndOutputSequences/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (string->bytevector \"A\\nB\" (make-transcoder (latin-1-codec) (eol-style crnel)))",
        "write",
        "#vu8(65 13 133 66)",
    );
}
#[test]
fn java_1000_porttest_eolnormalizationcoversallstandardinputandoutputsequences_3() {
    check(
        "PortTest#eolNormalizationCoversAllStandardInputAndOutputSequences/3",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (bytevector->string #vu8(13 10) (make-transcoder (utf-8-codec) (eol-style none)))",
        "write",
        "\"\\r\\n\"",
    );
}
#[test]
fn java_1001_porttest_decodingerrorsarelazyandretaintheactualportcondition_1() {
    check(
        "PortTest#decodingErrorsAreLazyAndRetainTheActualPortCondition/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define p (open-bytevector-input-port #vu8(65 255 66) (make-transcoder (utf-8-codec) (eol-style none) (error-handling-mode raise)))) (list (get-char p) (guard (c ((i/o-decoding-error? c) (eq? (i/o-error-port c) p))) (get-char p)) (get-char p))",
        "write",
        "(#\\x41 #t #\\x42)",
    );
}
#[test]
fn java_1002_porttest_decodingerrorsarelazyandretaintheactualportcondition_2() {
    check(
        "PortTest#decodingErrorsAreLazyAndRetainTheActualPortCondition/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (bytevector->string #vu8(65 255 66) (native-transcoder))",
        "write",
        "\"A�B\"",
    );
}
#[test]
fn java_1003_porttest_decodingerrorsarelazyandretaintheactualportcondition_3() {
    check(
        "PortTest#decodingErrorsAreLazyAndRetainTheActualPortCondition/3",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (bytevector->string #vu8(65 255 66) (make-transcoder (utf-8-codec) (eol-style none) (error-handling-mode ignore)))",
        "write",
        "\"AB\"",
    );
}
#[test]
fn java_1004_porttest_decodingerrorsarelazyandretaintheactualportcondition_4() {
    check(
        "PortTest#decodingErrorsAreLazyAndRetainTheActualPortCondition/4",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (bytevector->string #vu8(240 159) (native-transcoder))",
        "write",
        "\"�\"",
    );
}
#[test]
fn java_1005_porttest_linenormalizationreturnsavalidcrbeforereportingthefollowingbadbyte_1() {
    check(
        "PortTest#lineNormalizationReturnsAValidCrBeforeReportingTheFollowingBadByte/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define p (open-bytevector-input-port #vu8(13 255 66) (make-transcoder (utf-8-codec) (eol-style lf) (error-handling-mode raise)))) (list (get-char p) (guard (c ((i/o-decoding-error? c) #t)) (get-char p)) (get-char p))",
        "write",
        "(#\\xa #t #\\x42)",
    );
}
#[test]
fn java_1006_porttest_latin1encodinghonorsallerrormodesandreportsthecharacter_1() {
    check(
        "PortTest#latin1EncodingHonorsAllErrorModesAndReportsTheCharacter/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (string->bytevector \"A\\x1f600;B\" (make-transcoder (latin-1-codec)))",
        "write",
        "#vu8(65 63 66)",
    );
}
#[test]
fn java_1007_porttest_latin1encodinghonorsallerrormodesandreportsthecharacter_2() {
    check(
        "PortTest#latin1EncodingHonorsAllErrorModesAndReportsTheCharacter/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (string->bytevector \"A\\x1f600;B\" (make-transcoder (latin-1-codec) (eol-style none) (error-handling-mode ignore)))",
        "write",
        "#vu8(65 66)",
    );
}
#[test]
fn java_1008_porttest_latin1encodinghonorsallerrormodesandreportsthecharacter_3() {
    check(
        "PortTest#latin1EncodingHonorsAllErrorModesAndReportsTheCharacter/3",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (let-values (((p extract) (open-bytevector-output-port (make-transcoder (latin-1-codec) (eol-style none) (error-handling-mode raise))))) (guard (c ((i/o-encoding-error? c) (list (eq? (i/o-error-port c) p) (i/o-encoding-error-char c)))) (put-string p \"\\x1f600;\")))",
        "write",
        "(#t #\\x1f600)",
    );
}
#[test]
fn java_1009_porttest_transcodingtransfersbinaryownershipbutpreservesoutputextraction_1() {
    check(
        "PortTest#transcodingTransfersBinaryOwnershipButPreservesOutputExtraction/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (let-values (((raw extract) (open-bytevector-output-port))) (let ((text (transcoded-port raw (native-transcoder)))) (list (guard (c ((assertion-violation? c) #t)) (put-u8 raw 1)) (begin (put-string text \"A\\x1f600;\") (extract)) (begin (put-char text #\\B) (close-port text) (extract)))))",
        "write",
        "(#t #vu8(65 240 159 152 128) #vu8(66))",
    );
}
#[test]
fn java_1010_porttest_transcodingtransfersbinaryownershipbutpreservesoutputextraction_2() {
    check(
        "PortTest#transcodingTransfersBinaryOwnershipButPreservesOutputExtraction/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define raw (open-bytevector-input-port #vu8(65 66))) (define text (begin (get-u8 raw) (transcoded-port raw (native-transcoder)))) (list (get-char text) (guard (c ((assertion-violation? c) #t)) (get-u8 raw)))",
        "write",
        "(#\\x42 #t)",
    );
}
#[test]
fn java_1011_porttest_callwithportpreservesmultiplevaluesandclosesonlyonnormalreturn_1() {
    check(
        "PortTest#callWithPortPreservesMultipleValuesAndClosesOnlyOnNormalReturn/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define p (open-string-input-port \"a\")) (let-values (((x y) (call-with-port p (lambda (p) (values 7 8))))) (list x y (guard (c ((assertion-violation? c) #t)) (get-char p))))",
        "write",
        "(7 8 #t)",
    );
}
#[test]
fn java_1012_porttest_callwithportpreservesmultiplevaluesandclosesonlyonnormalreturn_2() {
    check(
        "PortTest#callWithPortPreservesMultipleValuesAndClosesOnlyOnNormalReturn/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define p (open-string-input-port \"a\")) (call/cc (lambda (leave) (call-with-port p (lambda (p) (leave 1))))) (get-char p)",
        "write",
        "#\\x61",
    );
}
#[test]
fn java_1013_porttest_callwithportpreservesmultiplevaluesandclosesonlyonnormalreturn_3() {
    check(
        "PortTest#callWithPortPreservesMultipleValuesAndClosesOnlyOnNormalReturn/3",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (call-with-string-output-port (lambda (p) (put-string p \"ok\") (values 1 2)))",
        "write",
        "\"ok\"",
    );
}
#[test]
fn java_1014_porttest_callwithportpreservesmultiplevaluesandclosesonlyonnormalreturn_4() {
    check(
        "PortTest#callWithPortPreservesMultipleValuesAndClosesOnlyOnNormalReturn/4",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (call-with-bytevector-output-port (lambda (p) (put-string p \"AB\")) (native-transcoder))",
        "write",
        "#vu8(65 66)",
    );
}
#[test]
fn java_1015_porttest_standardtextportsarecreatedforeachevaluation_2() {
    check(
        "PortTest#standardTextPortsAreCreatedForEachEvaluation/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (and (eof-object? (read)) (not (eq? 'eof (eof-object))) (not (eq? '() (eof-object))))",
        "write",
        "#t",
    );
}
#[test]
fn java_1016_porttest_enumsyntaxrejectsunknownoptionsandsupportsimportrenaming_1() {
    check(
        "PortTest#enumSyntaxRejectsUnknownOptionsAndSupportsImportRenaming/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (make-transcoder (utf-8-codec) (eol-style windows))",
        "error",
        "compile",
    );
}
#[test]
fn java_1017_porttest_enumsyntaxrejectsunknownoptionsandsupportsimportrenaming_2() {
    check(
        "PortTest#enumSyntaxRejectsUnknownOptionsAndSupportsImportRenaming/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (error-handling-mode other)",
        "error",
        "compile",
    );
}
#[test]
fn java_1018_porttest_enumsyntaxrejectsunknownoptionsandsupportsimportrenaming_3() {
    check(
        "PortTest#enumSyntaxRejectsUnknownOptionsAndSupportsImportRenaming/3",
        "(import (rnrs base) (rename (rnrs io ports) (buffer-mode mode))) (buffer-mode? (mode block))",
        "write",
        "#t",
    );
}
#[test]
fn java_1019_porttest_fileoptionsareimmutablesetsofonesharedenumerationtype_1() {
    check(
        "PortTest#fileOptionsAreImmutableSetsOfOneSharedEnumerationType/1",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (enum-set->list (enum-set-universe (file-options)))",
        "write",
        "(no-create no-fail no-truncate)",
    );
}
#[test]
fn java_1020_porttest_fileoptionsareimmutablesetsofonesharedenumerationtype_2() {
    check(
        "PortTest#fileOptionsAreImmutableSetsOfOneSharedEnumerationType/2",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (enum-set->list (enum-set-union (file-options no-create) (file-options no-truncate no-create)))",
        "write",
        "(no-create no-truncate)",
    );
}
#[test]
fn java_1021_porttest_fileoptionsareimmutablesetsofonesharedenumerationtype_3() {
    check(
        "PortTest#fileOptionsAreImmutableSetsOfOneSharedEnumerationType/3",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (enum-set=? (file-options no-fail) (file-options no-fail no-fail))",
        "write",
        "#t",
    );
}
#[test]
fn java_1022_porttest_fileoptionsareimmutablesetsofonesharedenumerationtype_4() {
    check(
        "PortTest#fileOptionsAreImmutableSetsOfOneSharedEnumerationType/4",
        "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (file-options create)",
        "error",
        "syntax",
    );
}
#[test]
fn java_1023_primitivecancellationtest_normalprimitiveresultsandcyclesretaintheirexistingsemantics_1()
 {
    check(
        "PrimitiveCancellationTest#normalPrimitiveResultsAndCyclesRetainTheirExistingSemantics/1",
        "(import (rnrs)) (list (equal? \"😀\" (string #\\x1f600)) (equal? #vu8(1 2) (u8-list->bytevector '(1 2))) (bitwise-reverse-bit-field 3 0 4) (bitwise-reverse-bit-field 63 0 7))",
        "write",
        "(#t #t 12 126)",
    );
}
#[test]
fn java_1024_proceduraltransformertest_lambdatransformersusesyntaxcaseandthefullvm_1() {
    check(
        "ProceduralTransformerTest#lambdaTransformersUseSyntaxCaseAndTheFullVm/1",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax twice (lambda (s) (syntax-case s () ((_ e) #'(+ e e))))) (twice 21)",
        "write",
        "42",
    );
}
#[test]
fn java_1025_proceduraltransformertest_lambdatransformersusesyntaxcaseandthefullvm_2() {
    check(
        "ProceduralTransformerTest#lambdaTransformersUseSyntaxCaseAndTheFullVm/2",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax constant (lambda (s) (call/cc (lambda (k) (k #'42))))) constant",
        "write",
        "42",
    );
}
#[test]
fn java_1026_proceduraltransformertest_introducedbindingsandfreereferencesremainhygienic_1() {
    check(
        "ProceduralTransformerTest#introducedBindingsAndFreeReferencesRemainHygienic/1",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define x 3) (define-syntax swap (lambda (s) (syntax-case s () ((_ v) #'(let ((temporary 2)) (set! v temporary)))))) (define-syntax get-x (lambda (s) #'x)) (let ((temporary 100) (x 1)) (swap x) (list x temporary (get-x)))",
        "write",
        "(2 100 3)",
    );
}
#[test]
fn java_1027_proceduraltransformertest_introducedbindingsandfreereferencesremainhygienic_2() {
    check(
        "ProceduralTransformerTest#introducedBindingsAndFreeReferencesRemainHygienic/2",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (let ((x 11)) (let-syntax ((get (lambda (s) #'x))) (let ((x 99)) (get))))",
        "write",
        "11",
    );
}
#[test]
fn java_1028_proceduraltransformertest_transformerclosurespreservemutablestateacrossapplications_1()
{
    check(
        "ProceduralTransformerTest#transformerClosuresPreserveMutableStateAcrossApplications/1",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax serial (let ((n 0)) (lambda (s) (set! n (+ n 1)) (syntax-case s () ((k) (datum->syntax #'k n)))))) (list (serial) (serial) (serial))",
        "write",
        "(1 2 3)",
    );
}
#[test]
fn java_1029_proceduraltransformertest_variabletransformersexpandreadcallandassignmentuses_1() {
    check(
        "ProceduralTransformerTest#variableTransformersExpandReadCallAndAssignmentUses/1",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define cell (cons 1 2)) (define-syntax v (make-variable-transformer (lambda (s) (syntax-case s (set!) ((set! _ e) #'(set-car! cell e)) (id (identifier? #'id) #'(car cell)) ((_ e) #'(+ (car cell) e)))))) (set! v 9) (list v (v 0))",
        "write",
        "(9 9)",
    );
}
#[test]
fn java_1030_proceduraltransformertest_variabletransformersexpandreadcallandassignmentuses_2() {
    check(
        "ProceduralTransformerTest#variableTransformersExpandReadCallAndAssignmentUses/2",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax v (lambda (s) #'1)) (set! v 2)",
        "error",
        "compile",
    );
}
#[test]
fn java_1031_proceduraltransformertest_datumtosyntaxcanintroduceanintentionalcapturingbinding_1() {
    check(
        "ProceduralTransformerTest#datumToSyntaxCanIntroduceAnIntentionalCapturingBinding/1",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax loop (lambda (s) (syntax-case s () ((k body ...) (with-syntax ((break (datum->syntax #'k 'break))) #'(call/cc (lambda (break) body ...))))))) (loop (break 17))",
        "write",
        "17",
    );
}
#[test]
fn java_1032_proceduraltransformertest_temporariesbindonceanddonotcaptureuservariables_1() {
    check(
        "ProceduralTransformerTest#temporariesBindOnceAndDoNotCaptureUserVariables/1",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax once (lambda (s) (syntax-case s () ((_ e) (with-syntax (((t) (generate-temporaries #'(e)))) #'(let ((t e)) (+ t t))))))) (let ((temporary 100) (n 0)) (list (once (begin (set! n (+ n 1)) n)) temporary n))",
        "write",
        "(2 100 1)",
    );
}
#[test]
fn java_1033_proceduraltransformertest_boundandfreeidentitydistinguishinputfromintroducedidentifiers_1()
 {
    check(
        "ProceduralTransformerTest#boundAndFreeIdentityDistinguishInputFromIntroducedIdentifiers/1",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (let ((fred 17)) (define-syntax a (lambda (s) (syntax-case s () ((_ id) #'(b id fred))))) (define-syntax b (lambda (s) (syntax-case s () ((_ id1 id2) #`(list #,(free-identifier=? #'id1 #'id2) #,(bound-identifier=? #'id1 #'id2)))))) (a fred))",
        "write",
        "(#t #f)",
    );
}
#[test]
fn java_1034_proceduraltransformertest_boundandfreeidentitydistinguishinputfromintroducedidentifiers_2()
 {
    check(
        "ProceduralTransformerTest#boundAndFreeIdentityDistinguishInputFromIntroducedIdentifiers/2",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax same (lambda (s) (syntax-case s () ((_ x) (datum->syntax #'x (bound-identifier=? #'x #'a)))))) (same a)",
        "write",
        "#f",
    );
}
#[test]
fn java_1035_proceduraltransformertest_retainedoriginalinputshavethesameantimarkacrossapplications_1()
 {
    check(
        "ProceduralTransformerTest#retainedOriginalInputsHaveTheSameAntimarkAcrossApplications/1",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax same (let ((saved #f)) (lambda (s) (syntax-case s () ((_ id) (let ((result (and saved (bound-identifier=? saved #'id)))) (set! saved #'id) (datum->syntax #'id result))))))) (list (same x) (same x) (same y) (same y))",
        "write",
        "(#f #t #f #t)",
    );
}
#[test]
fn java_1036_proceduraltransformertest_retainedinputsignorelexicalsubstitutionsonlyforboundcomparison_1()
 {
    check(
        "ProceduralTransformerTest#retainedInputsIgnoreLexicalSubstitutionsOnlyForBoundComparison/1",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax compare (let ((saved #f)) (lambda (s) (syntax-case s () ((_ id) (let ((result (and saved (list (bound-identifier=? saved #'id) (free-identifier=? saved #'id))))) (set! saved #'id) (datum->syntax #'id (list 'quote result)))))))) (let ((x 1)) (let ((results (list (compare x) (let ((x 2)) (compare x))))) (or (equal? results '(#f (#t #f))) (equal? results '((#t #f) #f)))))",
        "write",
        "#t",
    );
}
#[test]
fn java_1037_proceduraltransformertest_retainedintroductionsmatchwithinoneapplicationanddifferacrossapplications_1()
 {
    check(
        "ProceduralTransformerTest#retainedIntroductionsMatchWithinOneApplicationAndDifferAcrossApplications/1",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax same (let ((saved #f)) (lambda (s) (syntax-case s () ((_ id) (let ((result (and saved (bound-identifier=? saved #'id)))) (set! saved #'id) (datum->syntax #'id result))))))) (define-syntax introduce (syntax-rules () ((_) (list (same x) (same x))))) (list (introduce) (introduce))",
        "write",
        "((#f #t) (#f #t))",
    );
}
#[test]
fn java_1038_proceduraltransformertest_datumtosyntaxretainstheantimarkofapreviousapplication_1() {
    check(
        "ProceduralTransformerTest#datumToSyntaxRetainsTheAntimarkOfAPreviousApplication/1",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax compare (let ((saved #f)) (lambda (s) (syntax-case s () ((_ id) (let ((result (and saved (bound-identifier=? (datum->syntax saved 'y) #'id)))) (set! saved #'id) (datum->syntax #'id result))))))) (list (compare x) (compare y))",
        "write",
        "(#f #t)",
    );
}
#[test]
fn java_1039_proceduraltransformertest_exportedproceduraltransformersretainprivatebindingsacrossimportrenaming_1()
 {
    check(
        "ProceduralTransformerTest#exportedProceduralTransformersRetainPrivateBindingsAcrossImportRenaming/1",
        "(library (private) (export get) (import (for (rnrs) run expand)) (define secret 41) (define-syntax get (lambda (s) #'(+ secret 1))))\n(import (rnrs) (rename (private) (get answer))) (let ((secret 100) (+ #f)) (answer))",
        "write",
        "42",
    );
}
#[test]
fn java_1040_proceduraltransformertest_returnedsyntaxcanintroducedefinitionsandinvokeothermacros_1()
{
    check(
        "ProceduralTransformerTest#returnedSyntaxCanIntroduceDefinitionsAndInvokeOtherMacros/1",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax declaration (lambda (s) (syntax-case s () ((_ name value) #'(begin (define name value)))))) (declaration answer 42) answer",
        "write",
        "42",
    );
}
#[test]
fn java_1041_proceduraltransformertest_returnedsyntaxcanintroducedefinitionsandinvokeothermacros_2()
{
    check(
        "ProceduralTransformerTest#returnedSyntaxCanIntroduceDefinitionsAndInvokeOtherMacros/2",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (letrec-syntax ((a (lambda (s) #'(b))) (b (lambda (s) #'42))) (a))",
        "write",
        "42",
    );
}
#[test]
fn java_1042_proceduraltransformertest_malformedtransformersandunwrappedsymbolsarerejected_1() {
    check(
        "ProceduralTransformerTest#malformedTransformersAndUnwrappedSymbolsAreRejected/1",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax m 1) (m)",
        "error",
        "syntax",
    );
}
#[test]
fn java_1043_proceduraltransformertest_malformedtransformersandunwrappedsymbolsarerejected_2() {
    check(
        "ProceduralTransformerTest#malformedTransformersAndUnwrappedSymbolsAreRejected/2",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax m (lambda (s) 'x)) (m)",
        "error",
        "syntax",
    );
}
#[test]
fn java_1044_proceduraltransformertest_malformedtransformersandunwrappedsymbolsarerejected_3() {
    check(
        "ProceduralTransformerTest#malformedTransformersAndUnwrappedSymbolsAreRejected/3",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax m (lambda (s) (values #'1 #'2))) (m)",
        "error",
        "syntax",
    );
}
#[test]
fn java_1045_proceduraltransformertest_malformedtransformersandunwrappedsymbolsarerejected_4() {
    check(
        "ProceduralTransformerTest#malformedTransformersAndUnwrappedSymbolsAreRejected/4",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax m (lambda (s) (syntax-violation 'm \"bad input\" s))) (m)",
        "error",
        "syntax",
    );
}
#[test]
fn java_1046_proceduraltransformertest_malformedtransformersandunwrappedsymbolsarerejected_5() {
    check(
        "ProceduralTransformerTest#malformedTransformersAndUnwrappedSymbolsAreRejected/5",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax m (lambda (s) (exit 0))) (m)",
        "error",
        "syntax",
    );
}
#[test]
fn java_1047_proceduraltransformertest_malformedtransformersandunwrappedsymbolsarerejected_6() {
    check(
        "ProceduralTransformerTest#malformedTransformersAndUnwrappedSymbolsAreRejected/6",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax m (lambda (s) (let loop () (loop)))) (m)",
        "error",
        "resource",
    );
}
#[test]
fn java_1048_proceduraltransformertest_quasisyntaxevaluatesunsyntaxandsplicesintolistsvectorsanddottedtails_1()
 {
    check(
        "ProceduralTransformerTest#quasiSyntaxEvaluatesUnsyntaxAndSplicesIntoListsVectorsAndDottedTails/1",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (let ((b #'b) (cs (list #'c #'d))) (list (syntax->datum #`(a #,b #,@cs)) (syntax->datum #`#(a #,b #,@cs)) (syntax->datum #`(a . #, #'tail)) (syntax->datum (quasisyntax (a (unsyntax #'b #'c) (unsyntax-splicing))))))",
        "write",
        "((a b c d) #(a b c d) (a . tail) (a b c))",
    );
}
#[test]
fn java_1049_proceduraltransformertest_nestedquasisyntaxonlyevaluatesatthecorrespondingdepth_1() {
    check(
        "ProceduralTransformerTest#nestedQuasiSyntaxOnlyEvaluatesAtTheCorrespondingDepth/1",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (let ((x #'name)) (syntax->datum #`(a #`(b #,x #,#,x))))",
        "write",
        "(a (quasisyntax (b (unsyntax x) (unsyntax name))))",
    );
}
#[test]
fn java_1050_proceduraltransformertest_nestedquasisyntaxonlyevaluatesatthecorrespondingdepth_2() {
    check(
        "ProceduralTransformerTest#nestedQuasiSyntaxOnlyEvaluatesAtTheCorrespondingDepth/2 [输入 1]",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) #,1",
        "error",
        "compile",
    );
    check(
        "ProceduralTransformerTest#nestedQuasiSyntaxOnlyEvaluatesAtTheCorrespondingDepth/2 [输入 2]",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) #,@'(1)",
        "error",
        "compile",
    );
    check(
        "ProceduralTransformerTest#nestedQuasiSyntaxOnlyEvaluatesAtTheCorrespondingDepth/2 [输入 3]",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) #`#,@'(1)",
        "error",
        "compile",
    );
    check(
        "ProceduralTransformerTest#nestedQuasiSyntaxOnlyEvaluatesAtTheCorrespondingDepth/2 [输入 4]",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (quasisyntax (unsyntax))",
        "error",
        "compile",
    );
    check(
        "ProceduralTransformerTest#nestedQuasiSyntaxOnlyEvaluatesAtTheCorrespondingDepth/2 [输入 5]",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (quasisyntax (unsyntax 1 2))",
        "error",
        "compile",
    );
    check(
        "ProceduralTransformerTest#nestedQuasiSyntaxOnlyEvaluatesAtTheCorrespondingDepth/2 [输入 6]",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) #`(a . #,@'(1))",
        "error",
        "compile",
    );
}
#[test]
fn java_1051_proceduraltransformertest_nestedquasisyntaxonlyevaluatesatthecorrespondingdepth_3() {
    check(
        "ProceduralTransformerTest#nestedQuasiSyntaxOnlyEvaluatesAtTheCorrespondingDepth/3",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) #`(a #,@#'not-a-list)",
        "error",
        "syntax",
    );
}
#[test]
fn java_1052_proceduraltransformertest_derivedtransformerscanbereturnedbyarbitraryexpressions_1() {
    check(
        "ProceduralTransformerTest#derivedTransformersCanBeReturnedByArbitraryExpressions/1",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax items (let ((ignored 1)) (syntax-rules () ((_ x ...) (list x ...))))) (items 1 2 3)",
        "write",
        "(1 2 3)",
    );
}
#[test]
fn java_1053_proceduraltransformertest_derivedtransformerscanbereturnedbyarbitraryexpressions_2() {
    check(
        "ProceduralTransformerTest#derivedTransformersCanBeReturnedByArbitraryExpressions/2",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax v (let () (identifier-syntax 42))) v",
        "write",
        "42",
    );
}
#[test]
fn java_1054_proceduraltransformertest_derivedtransformerscanbereturnedbyarbitraryexpressions_3() {
    check(
        "ProceduralTransformerTest#derivedTransformersCanBeReturnedByArbitraryExpressions/3",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define p (cons 1 2)) (define-syntax v (let () (identifier-syntax (name (car p)) ((set! target value) (set-car! p value))))) (set! v 9) v",
        "write",
        "9",
    );
}
#[test]
fn java_1055_proceduraltransformertest_derivedtransformerscanbereturnedbyarbitraryexpressions_4() {
    check(
        "ProceduralTransformerTest#derivedTransformersCanBeReturnedByArbitraryExpressions/4",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax m (syntax-rules ())) (m)",
        "error",
        "syntax",
    );
}
#[test]
fn java_1056_proceduraltransformertest_derivedtransformerscanbereturnedbyarbitraryexpressions_5() {
    check(
        "ProceduralTransformerTest#derivedTransformersCanBeReturnedByArbitraryExpressions/5",
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax m (let () (syntax-rules ()))) (m)",
        "error",
        "syntax",
    );
}
#[test]
fn java_1057_programcontexttest_defaultcommandlinecontainsthesourcename_1() {
    check(
        "ProgramContextTest#defaultCommandLineContainsTheSourceName/1",
        "(import (rnrs programs)) (command-line)",
        "write",
        "(\"embedded.ss\")",
    );
}
#[test]
fn java_1058_quasiquoteliteraltest_insertedmutableobjectsretainidentityandmutability_1() {
    check(
        "QuasiquoteLiteralTest#insertedMutableObjectsRetainIdentityAndMutability/1",
        "(import (rnrs) (rnrs mutable-pairs)) (let* ((p (list 1 2)) (v (vector 3 4)) (q `(,p ,v)) (r `#(,p ,v))) (set-car! p 9) (vector-set! v 0 8) (list (eq? p (car q)) (eq? v (vector-ref r 1)) (car q) (vector-ref r 1)))",
        "write",
        "(#t #t (9 2) #(8 4))",
    );
}
#[test]
fn java_1059_quasiquoteliteraltest_literalfoldingdoesnothidemalformedmarkersormultiplevalues_1() {
    check(
        "QuasiquoteLiteralTest#literalFoldingDoesNotHideMalformedMarkersOrMultipleValues/1 [输入 1]",
        "`(a (unquote 1 . 2))",
        "error",
        "compile",
    );
    check(
        "QuasiquoteLiteralTest#literalFoldingDoesNotHideMalformedMarkersOrMultipleValues/1 [输入 2]",
        "`#(quasiquote)",
        "error",
        "compile",
    );
    check(
        "QuasiquoteLiteralTest#literalFoldingDoesNotHideMalformedMarkersOrMultipleValues/1 [输入 3]",
        "`(a . (unquote 1 2))",
        "error",
        "compile",
    );
}
#[test]
fn java_1060_quasiquoteliteraltest_literalfoldingdoesnothidemalformedmarkersormultiplevalues_2() {
    check(
        "QuasiquoteLiteralTest#literalFoldingDoesNotHideMalformedMarkersOrMultipleValues/2 [输入 1]",
        "`(a (unquote 1 . 2))",
        "error_any",
        "",
    );
    check(
        "QuasiquoteLiteralTest#literalFoldingDoesNotHideMalformedMarkersOrMultipleValues/2 [输入 2]",
        "`#(quasiquote)",
        "error_any",
        "",
    );
    check(
        "QuasiquoteLiteralTest#literalFoldingDoesNotHideMalformedMarkersOrMultipleValues/2 [输入 3]",
        "`(a . (unquote 1 2))",
        "error_any",
        "",
    );
}
#[test]
fn java_1061_quasiquoteliteraltest_literalfoldingdoesnothidemalformedmarkersormultiplevalues_3() {
    check(
        "QuasiquoteLiteralTest#literalFoldingDoesNotHideMalformedMarkersOrMultipleValues/3",
        "`(1 ,(values 2 3) 4)",
        "error",
        "values",
    );
}
#[test]
fn java_1062_quasiquoteliteraltest_literalfoldingdoesnothidemalformedmarkersormultiplevalues_4() {
    check(
        "QuasiquoteLiteralTest#literalFoldingDoesNotHideMalformedMarkersOrMultipleValues/4",
        "`(1 ,(values 2 3) 4)",
        "error_any",
        "",
    );
}
#[test]
fn java_1063_r5rscompatibilitycontracttest_exactdivisionkeepspracticallyunboundedintegersinsteadofpassingthroughdouble_1()
 {
    check(
        "R5rsCompatibilityContractTest#exactDivisionKeepsPracticallyUnboundedIntegersInsteadOfPassingThroughDouble/1",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (define a (expt 10 200)) (define n (+ (* a a) 13)) (define d (+ a 3)) (list (= (quotient n d) (- a 3)) (remainder n d) (= (modulo (- n) d) (- d 22)) (exact? (quotient n d)))",
        "write",
        "(#t 22 #t #t)",
    );
}
#[test]
fn java_1064_r5rscompatibilitycontracttest_outofrangeinexactintegerresultsusetheexplicitrestrictionpolicy_1()
 {
    check(
        "R5rsCompatibilityContractTest#outOfRangeInexactIntegerResultsUseTheExplicitRestrictionPolicy/1 [输入 1]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((implementation-restriction-violation? c) 'restricted)) (quotient (expt 10 400) 1.0) 'unexpected)",
        "write",
        "restricted",
    );
    check(
        "R5rsCompatibilityContractTest#outOfRangeInexactIntegerResultsUseTheExplicitRestrictionPolicy/1 [输入 2]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((implementation-restriction-violation? c) 'restricted)) (quotient (- (expt 10 400)) 1.0) 'unexpected)",
        "write",
        "restricted",
    );
    check(
        "R5rsCompatibilityContractTest#outOfRangeInexactIntegerResultsUseTheExplicitRestrictionPolicy/1 [输入 3]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((implementation-restriction-violation? c) 'restricted)) (modulo -1.0 (expt 10 400)) 'unexpected)",
        "write",
        "restricted",
    );
    check(
        "R5rsCompatibilityContractTest#outOfRangeInexactIntegerResultsUseTheExplicitRestrictionPolicy/1 [输入 4]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((implementation-restriction-violation? c) 'restricted)) (modulo 1.0 (- (expt 10 400))) 'unexpected)",
        "write",
        "restricted",
    );
}
#[test]
fn java_1065_r5rscompatibilitycontracttest_outofrangeinexactintegerresultsusetheexplicitrestrictionpolicy_2()
 {
    check(
        "R5rsCompatibilityContractTest#outOfRangeInexactIntegerResultsUseTheExplicitRestrictionPolicy/2",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (define n (expt 2 1023)) (list (integer? (quotient n 1.0)) (= (quotient n 1.0) n) (remainder n 1.0))",
        "write",
        "(#t #t 0.0)",
    );
}
#[test]
fn java_1066_r5rscompatibilitycontracttest_conversionaliasespreserveidentitycomplexcomponentsandidempotence_1()
 {
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/1",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (define z 3/2+5/4i) (define exact-z (inexact->exact (exact->inexact z))) (list (eq? exact->inexact inexact) (eq? inexact->exact exact) (= exact-z z) (exact? exact-z) (eqv? (exact->inexact (exact->inexact z)) (exact->inexact z)) (eqv? (inexact->exact (inexact->exact z)) z) (eqv? (exact->inexact +inf.0) +inf.0))",
        "write",
        "(#t #t #t #t #t #t #t)",
    );
}
#[test]
fn java_1067_r5rscompatibilitycontracttest_conversionaliasespreserveidentitycomplexcomponentsandidempotence_2()
 {
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/2 [输入 1]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (quotient 1 0) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/2 [输入 2]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (quotient 1 -0.0) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/2 [输入 3]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (quotient 1/2 1) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/2 [输入 4]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (quotient 1 +inf.0) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/2 [输入 5]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (quotient +nan.0 1) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/2 [输入 6]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (quotient #f 1) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/2 [输入 7]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (remainder 1 0) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/2 [输入 8]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (remainder 1 -0.0) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/2 [输入 9]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (remainder 1/2 1) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/2 [输入 10]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (remainder 1 +inf.0) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/2 [输入 11]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (remainder +nan.0 1) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/2 [输入 12]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (remainder #f 1) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/2 [输入 13]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (modulo 1 0) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/2 [输入 14]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (modulo 1 -0.0) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/2 [输入 15]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (modulo 1/2 1) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/2 [输入 16]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (modulo 1 +inf.0) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/2 [输入 17]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (modulo +nan.0 1) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/2 [输入 18]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (modulo #f 1) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_1068_r5rscompatibilitycontracttest_conversionaliasespreserveidentitycomplexcomponentsandidempotence_3()
 {
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/3 [输入 1]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (exact->inexact #f) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#conversionAliasesPreserveIdentityComplexComponentsAndIdempotence/3 [输入 2]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (inexact->exact #f) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_1069_r5rscompatibilitycontracttest_promiseforcingusescurrentdynamichandlersandcachesonlythecompletedvalue_1()
 {
    check(
        "R5rsCompatibilityContractTest#promiseForcingUsesCurrentDynamicHandlersAndCachesOnlyTheCompletedValue/1",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (let ((x 40) (entries '())) (let ((p (delay (begin (set! entries (cons 'forced entries)) (+ x (raise-continuable 'need)))))) (set! x 41) (let* ((a (with-exception-handler (lambda (c) 1) (lambda () (force p)))) (b (with-exception-handler (lambda (c) 99) (lambda () (force p))))) (list a b entries))))",
        "write",
        "(42 42 (forced))",
    );
}
#[test]
fn java_1070_r5rscompatibilitycontracttest_promiseforcingusescurrentdynamichandlersandcachesonlythecompletedvalue_2()
 {
    check(
        "R5rsCompatibilityContractTest#promiseForcingUsesCurrentDynamicHandlersAndCachesOnlyTheCompletedValue/2",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (let ((leave #f) (count 0)) (let ((p (delay (begin (set! count (+ count 1)) (if (= count 1) (leave 'escaped) 42))))) (let* ((a (call/cc (lambda (k) (set! leave k) (force p)))) (b (force p)) (c (force p))) (list a b c count))))",
        "write",
        "(escaped 42 42 2)",
    );
}
#[test]
fn java_1071_r5rscompatibilitycontracttest_environmentkeywordsarethesamer6rsbindingsandauxiliaryliterals_5()
 {
    check(
        "R5rsCompatibilityContractTest#environmentKeywordsAreTheSameR6rsBindingsAndAuxiliaryLiterals/5",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (eval '(let ((xs (list 1 2 3))) (let-syntax ((identity (syntax-rules () ((_ x) x)))) (list (identity (quotient -13 4)) (cond ((assq 'x '((x . 42))) => cdr) (else #f)) (case (car xs) ((1) 'yes) (else 'no))))) (scheme-report-environment 5))",
        "write",
        "(-3 42 yes)",
    );
}
#[test]
fn java_1072_r5rscompatibilitycontracttest_environmentkeywordsarethesamer6rsbindingsandauxiliaryliterals_6()
 {
    check(
        "R5rsCompatibilityContractTest#environmentKeywordsAreTheSameR6rsBindingsAndAuxiliaryLiterals/6",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (eval '(let ((x '42)) (letrec-syntax ((pick (syntax-rules () ((_ a b ...) a)))) (pick x 'ignored))) (null-environment 5))",
        "write",
        "42",
    );
}
#[test]
fn java_1073_r5rscompatibilitycontracttest_bothenvironmentconstructorsrequireexactlyfiveandrejectwrongarity_1()
 {
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/1 [输入 1]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (null-environment 4) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/1 [输入 2]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (null-environment 6) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/1 [输入 3]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (null-environment 5.0) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/1 [输入 4]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (null-environment 5/2) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/1 [输入 5]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (null-environment #t) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/1 [输入 6]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (null-environment 'five) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/1 [输入 7]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (null-environment 5+1i) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/1 [输入 8]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (scheme-report-environment 4) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/1 [输入 9]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (scheme-report-environment 6) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/1 [输入 10]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (scheme-report-environment 5.0) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/1 [输入 11]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (scheme-report-environment 5/2) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/1 [输入 12]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (scheme-report-environment #t) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/1 [输入 13]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (scheme-report-environment 'five) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/1 [输入 14]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (scheme-report-environment 5+1i) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_1074_r5rscompatibilitycontracttest_bothenvironmentconstructorsrequireexactlyfiveandrejectwrongarity_2()
 {
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/2 [输入 1]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (null-environment ) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/2 [输入 2]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (null-environment 5 5) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/2 [输入 3]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (scheme-report-environment ) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/2 [输入 4]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (scheme-report-environment 5 5) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_1075_r5rscompatibilitycontracttest_bothenvironmentconstructorsrequireexactlyfiveandrejectwrongarity_3()
 {
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/3 [输入 1]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (eval ''42 (null-environment #e5.0))",
        "write",
        "42",
    );
    check(
        "R5rsCompatibilityContractTest#bothEnvironmentConstructorsRequireExactlyFiveAndRejectWrongArity/3 [输入 2]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (eval ''42 (scheme-report-environment #e5.0))",
        "write",
        "42",
    );
}
#[test]
fn java_1076_r5rscompatibilitycontracttest_delayishygienicunderrenamingandshadowswithoutcapturinglambdaorprivatenames_1()
 {
    check(
        "R5rsCompatibilityContractTest#delayIsHygienicUnderRenamingAndShadowsWithoutCapturingLambdaOrPrivateNames/1",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (let ((actual-force force)) (let ((lambda #f) (force (lambda (x) 'shadow)) (%make-promise #f)) (let ((p (delay (let ((force 42)) force)))) (list (actual-force p) (force p)))))",
        "write",
        "(42 shadow)",
    );
}
#[test]
fn java_1077_r5rscompatibilitycontracttest_delayishygienicunderrenamingandshadowswithoutcapturinglambdaorprivatenames_2()
 {
    check(
        "R5rsCompatibilityContractTest#delayIsHygienicUnderRenamingAndShadowsWithoutCapturingLambdaOrPrivateNames/2",
        "(import (rnrs base) (prefix (rnrs r5rs) r:)) (let-syntax ((make (syntax-rules () ((_ n) (let ((x n)) (r:delay x)))))) (let ((x 0)) (r:force (make 42))))",
        "write",
        "42",
    );
}
#[test]
fn java_1078_r5rscompatibilitycontracttest_everycompatibilityprocedureanddelaychecksitscallshape_1()
{
    check(
        "R5rsCompatibilityContractTest#everyCompatibilityProcedureAndDelayChecksItsCallShape/1 [输入 1]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (exact->inexact) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#everyCompatibilityProcedureAndDelayChecksItsCallShape/1 [输入 2]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (inexact->exact 1 2) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#everyCompatibilityProcedureAndDelayChecksItsCallShape/1 [输入 3]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (quotient 1) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#everyCompatibilityProcedureAndDelayChecksItsCallShape/1 [输入 4]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (remainder 1 2 3) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#everyCompatibilityProcedureAndDelayChecksItsCallShape/1 [输入 5]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (modulo) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#everyCompatibilityProcedureAndDelayChecksItsCallShape/1 [输入 6]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (force) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#everyCompatibilityProcedureAndDelayChecksItsCallShape/1 [输入 7]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (force (delay 1) 2) #f)",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#everyCompatibilityProcedureAndDelayChecksItsCallShape/1 [输入 8]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (force 42) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_1079_r5rscompatibilitycontracttest_everycompatibilityprocedureanddelaychecksitscallshape_2()
{
    check(
        "R5rsCompatibilityContractTest#everyCompatibilityProcedureAndDelayChecksItsCallShape/2 [输入 1]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((syntax-violation? c) #t)) (eval '(delay) (environment '(rnrs) '(rnrs r5rs))))",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#everyCompatibilityProcedureAndDelayChecksItsCallShape/2 [输入 2]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((syntax-violation? c) #t)) (eval '(delay 1 2) (environment '(rnrs) '(rnrs r5rs))))",
        "write",
        "#t",
    );
    check(
        "R5rsCompatibilityContractTest#everyCompatibilityProcedureAndDelayChecksItsCallShape/2 [输入 3]",
        "(import (rnrs) (rnrs r5rs) (rnrs eval)) (guard (c ((syntax-violation? c) #t)) (eval '(delay . 1) (environment '(rnrs) '(rnrs r5rs))))",
        "write",
        "#t",
    );
}
#[test]
fn java_1080_readertest_nestedcommentsandquoteareread_2() {
    check(
        "ReaderTest#nestedCommentsAndQuoteAreRead/2",
        "'(1 #t)",
        "write",
        "(1 #t)",
    );
}
#[test]
fn java_1081_recordcontracttest_implicitnameskeepmacrointroductionmarksandavoidoutervariables_1() {
    check(
        "RecordContractTest#implicitNamesKeepMacroIntroductionMarksAndAvoidOuterVariables/1",
        "(import (rnrs) (rnrs eval)) (let ((make-t 0) (t? 0) (t-x 0)) (define-syntax go (syntax-rules () ((_ value) (let () (define-record-type t (fields x)) (let ((r (make-t value))) (list (t-x r) (t? r))))))) (append (go 42) (list make-t t? t-x)))",
        "write",
        "(42 #t 0 0 0)",
    );
}
#[test]
fn java_1082_recordcontracttest_implicitmutablenameskeeptherecordcontextinbothmacroengines_1() {
    check(
        "RecordContractTest#implicitMutableNamesKeepTheRecordContextInBothMacroEngines/1 [输入 1]",
        "(import (rnrs) (rnrs eval)) (let ((make-t 0) (t? 0) (t-x 0) (t-x-set! 0)) (define-syntax go (syntax-rules () ((_ v) (let () (define-record-type t (fields (mutable x))) (define r (make-t v)) (t-x-set! r 42) (list (t-x r) (t? r)))))) (go 7))",
        "write",
        "(42 #t)",
    );
    check(
        "RecordContractTest#implicitMutableNamesKeepTheRecordContextInBothMacroEngines/1 [输入 2]",
        "(import (rnrs) (rnrs eval)) (let ((make-t 0) (t? 0) (t-x 0) (t-x-set! 0)) (define-syntax go (lambda (stx) (syntax-case stx () ((_ v) #'(let () (define-record-type t (fields (mutable x))) (define r (make-t v)) (t-x-set! r 42) (list (t-x r) (t? r))))))) (go 7))",
        "write",
        "(42 #t)",
    );
}
#[test]
fn java_1083_recordcontracttest_nestedintroductionsandrepeatedexpansionskeepindependentrecords_1() {
    check(
        "RecordContractTest#nestedIntroductionsAndRepeatedExpansionsKeepIndependentRecords/1",
        "(import (rnrs) (rnrs eval)) (define-syntax make (syntax-rules () ((_ value) (let () (define-record-type t (fields x)) (let ((r (make-t value))) (list r t? t-x)))))) (define-syntax twice (syntax-rules () ((_ x y) (list (make x) (make y))))) (define rs (twice 1 2)) (define a (car rs)) (define b (cadr rs)) (list ((caddr a) (car a)) ((caddr b) (car b)) ((cadr a) (car b)) ((cadr b) (car a)))",
        "write",
        "(1 2 #f #f)",
    );
}
#[test]
fn java_1084_recordcontracttest_implicitnamesmatchexplicitcontextualnameswithcapturedtypeandfieldnames_1()
 {
    check(
        "RecordContractTest#implicitNamesMatchExplicitContextualNamesWithCapturedTypeAndFieldNames/1",
        "(import (rnrs) (rnrs eval)) (define-syntax build (syntax-rules () ((_ type field maker getter pred) (let () (define-record-type type (fields field)) (define r (maker 42)) (list (getter r) (pred r)))))) (build t x make-t t-x t?)",
        "write",
        "(42 #t)",
    );
}
#[test]
fn java_1085_recordcontracttest_implicitnamesmatchexplicitcontextualnameswithcapturedtypeandfieldnames_2()
 {
    check(
        "RecordContractTest#implicitNamesMatchExplicitContextualNamesWithCapturedTypeAndFieldNames/2",
        "(import (rnrs) (rnrs eval)) (define-syntax build (syntax-rules () ((_ field) (let () (define-record-type t (fields field)) (t-x (make-t 42)))))) (build x)",
        "write",
        "42",
    );
}
#[test]
fn java_1086_recordcontracttest_implicitnamesmatchexplicitcontextualnameswithcapturedtypeandfieldnames_3()
 {
    check(
        "RecordContractTest#implicitNamesMatchExplicitContextualNamesWithCapturedTypeAndFieldNames/3",
        "(import (rnrs) (rnrs eval)) (define-syntax build (syntax-rules () ((_ type maker getter) (let () (define-record-type type (fields x)) (getter (maker 42)))))) (build t make-t t-x)",
        "write",
        "42",
    );
}
#[test]
fn java_1087_recordcontracttest_importedrecordmacrosretainimplicitnamesacrossrenamingandeval_1() {
    check(
        "RecordContractTest#importedRecordMacrosRetainImplicitNamesAcrossRenamingAndEval/1",
        "(library (record maker) (export build) (import (rnrs)) (define-syntax build (syntax-rules () ((_ v) (let () (define-record-type t (fields (mutable x))) (define r (make-t v)) (t-x-set! r (+ (t-x r) 1)) (list (t-x r) (t? r)))))))\n(import (rnrs) (rnrs eval) (rename (record maker) (build construct))) (list (let ((make-t 0) (t-x 0) (t-x-set! 0) (t? 0)) (construct 41)) (eval '(let ((make-t 0) (t-x 0) (t-x-set! 0) (t? 0)) (build 42)) (environment '(rnrs) '(record maker))))",
        "write",
        "((42 #t) (43 #t))",
    );
}
#[test]
fn java_1088_recordcontracttest_explicitsyntacticprotocolsmustbeproceduresincludingfalse_4() {
    check(
        "RecordContractTest#explicitSyntacticProtocolsMustBeProceduresIncludingFalse/4",
        "(import (rnrs) (rnrs eval)) (define-record-type t (fields x)) (t-x (make-t 42))",
        "write",
        "42",
    );
}
#[test]
fn java_1089_recordcontracttest_parentrtdclauserequiresbothdescriptorsandmatchingtypes_4() {
    check(
        "RecordContractTest#parentRtdClauseRequiresBothDescriptorsAndMatchingTypes/4",
        "(import (rnrs) (rnrs eval)) (define-record-type t (fields x)) (define-record-type u (parent-rtd (record-type-descriptor t) (record-constructor-descriptor t)) (fields y)) (define r (make-u 41 42)) (list (t-x r) (u-y r))",
        "write",
        "(41 42)",
    );
}
#[test]
fn java_1090_recordcontracttest_syntacticexpressionsrunonceandprotocolscanrefertoothergeneratedbindings_1()
 {
    check(
        "RecordContractTest#syntacticExpressionsRunOnceAndProtocolsCanReferToOtherGeneratedBindings/1",
        "(import (rnrs) (rnrs eval)) (define events '()) (define-record-type t (fields x)) (define-record-type u (fields y) (parent-rtd (begin (set! events (cons 'rtd events)) (record-type-descriptor t)) (begin (set! events (cons 'cd events)) (record-constructor-descriptor t))) (protocol (begin (set! events (cons 'expression events)) (lambda (n) (set! events (cons 'protocol events)) (lambda (x) (let ((r ((n x) 1))) (if (u? r) r (assertion-violation #f \"bad\")))))))) (define r (make-u 42)) (list (t-x r) (u? r) (list-sort (lambda (a b) (string<? (symbol->string a) (symbol->string b))) events))",
        "write",
        "(42 #t (cd expression protocol rtd))",
    );
}
#[test]
fn java_1091_recordcontracttest_proceduraldefaultsandcustomprotocolskeepseparatecontracts_1() {
    check(
        "RecordContractTest#proceduralDefaultsAndCustomProtocolsKeepSeparateContracts/1",
        "(import (rnrs) (rnrs eval)) (define t (make-record-type-descriptor 't #f #f #f #f '#((immutable x)))) (define u (make-record-type-descriptor 'u t #f #f #f '#((immutable y)))) (define tc (make-record-constructor-descriptor t #f #f)) (define uc (make-record-constructor-descriptor u tc (lambda (n) (lambda (v) ((n v) (+ v 1)))))) (define r ((record-constructor uc) 41)) (list ((record-accessor t 0) r) ((record-accessor u 0) r))",
        "write",
        "(41 42)",
    );
}
#[test]
fn java_1092_recordcontracttest_nongenerativecompatibilitycheckseverycomponentbutignoresdisplayname_1()
 {
    check(
        "RecordContractTest#nongenerativeCompatibilityChecksEveryComponentButIgnoresDisplayName/1",
        "(import (rnrs) (rnrs eval)) (define a (make-record-type-descriptor 'one #f 'same #f #f '#((mutable x) (immutable x))) ) (eqv? a (make-record-type-descriptor 'other #f 'same #f #f '#((mutable x) (immutable x))))",
        "write",
        "#t",
    );
}
#[test]
fn java_1093_recordtest_defaultconstructorsinitializeinheritedfieldsinorder_1() {
    check(
        "RecordTest#defaultConstructorsInitializeInheritedFieldsInOrder/1",
        "(import (rnrs)) (define point (make-record-type-descriptor 'point #f #f #f #f '#((mutable x) (immutable y)))) (define color (make-record-type-descriptor 'color point #f #f #f '#((immutable c)))) (define new (record-constructor (make-record-constructor-descriptor color #f #f))) (define p (new 1 2 'red)) (list ((record-accessor point 0) p) ((record-accessor point 1) p) ((record-accessor color 0) p) ((record-predicate point) p) ((record-predicate color) p) ((record-predicate color) ((record-constructor (make-record-constructor-descriptor point #f #f)) 1 2)))",
        "write",
        "(1 2 red #t #t #f)",
    );
}
#[test]
fn java_1094_recordtest_defaultconstructorsinitializeinheritedfieldsinorder_2() {
    check(
        "RecordTest#defaultConstructorsInitializeInheritedFieldsInOrder/2",
        "(import (rnrs)) (define point (make-record-type-descriptor 'point #f #f #f #f '#((mutable x) (immutable y)))) (define color (make-record-type-descriptor 'color point #f #f #f '#((immutable c)))) ((record-constructor (make-record-constructor-descriptor color #f #f)) 1 2)",
        "error",
        "assertion",
    );
}
#[test]
fn java_1095_recordtest_mutatorsrespecttypeandfieldoffsets_1() {
    check(
        "RecordTest#mutatorsRespectTypeAndFieldOffsets/1",
        "(import (rnrs)) (define point (make-record-type-descriptor 'point #f #f #f #f '#((mutable x) (immutable y)))) (define color (make-record-type-descriptor 'color point #f #f #f '#((immutable c)))) (define p ((record-constructor (make-record-constructor-descriptor color #f #f)) 1 2 'red)) ((record-mutator point 0) p 9) ((record-accessor point 0) p)",
        "write",
        "9",
    );
}
#[test]
fn java_1096_recordtest_mutatorsrespecttypeandfieldoffsets_2() {
    check(
        "RecordTest#mutatorsRespectTypeAndFieldOffsets/2",
        "(import (rnrs)) (define point (make-record-type-descriptor 'point #f #f #f #f '#((mutable x) (immutable y)))) (define color (make-record-type-descriptor 'color point #f #f #f '#((immutable c)))) (record-mutator point 1)",
        "error",
        "assertion",
    );
}
#[test]
fn java_1097_recordtest_mutatorsrespecttypeandfieldoffsets_3() {
    check(
        "RecordTest#mutatorsRespectTypeAndFieldOffsets/3",
        "(import (rnrs)) (define point (make-record-type-descriptor 'point #f #f #f #f '#((mutable x) (immutable y)))) (define color (make-record-type-descriptor 'color point #f #f #f '#((immutable c)))) (record-accessor point 2)",
        "error",
        "assertion",
    );
}
#[test]
fn java_1098_recordtest_mutatorsrespecttypeandfieldoffsets_4() {
    check(
        "RecordTest#mutatorsRespectTypeAndFieldOffsets/4",
        "(import (rnrs)) (define point (make-record-type-descriptor 'point #f #f #f #f '#((mutable x) (immutable y)))) (define color (make-record-type-descriptor 'color point #f #f #f '#((immutable c)))) ((record-accessor point 0) 1)",
        "error",
        "assertion",
    );
}
#[test]
fn java_1099_recordtest_nongenerativeidentitiesarecompatibleorrejected_1() {
    check(
        "RecordTest#nongenerativeIdentitiesAreCompatibleOrRejected/1",
        "(import (rnrs)) (define a (make-record-type-descriptor 'a #f 'stable #f #f '#((mutable x)))) (define b (make-record-type-descriptor 'another-name #f 'stable #f #f '#((mutable x)))) (list (eq? a b) (record-type-generative? a) (record-type-generative? (make-record-type-descriptor 'a #f #f #f #f '#())) (record-type-uid a) (record-type-field-names a))",
        "write",
        "(#t #f #t stable #(x))",
    );
}
#[test]
fn java_1100_recordtest_nongenerativeidentitiesarecompatibleorrejected_2() {
    check(
        "RecordTest#nongenerativeIdentitiesAreCompatibleOrRejected/2",
        "(import (rnrs)) (make-record-type-descriptor 'a #f 'same #f #f '#((mutable x))) (make-record-type-descriptor 'a #f 'same #f #f '#((immutable x)))",
        "error",
        "assertion",
    );
}
#[test]
fn java_1101_recordtest_nongenerativeidentitiesarecompatibleorrejected_3() {
    check(
        "RecordTest#nongenerativeIdentitiesAreCompatibleOrRejected/3",
        "(import (rnrs)) (eq? (make-record-type-descriptor 'a #f #f #f #f '#()) (make-record-type-descriptor 'a #f #f #f #f '#()))",
        "write",
        "#f",
    );
}
#[test]
fn java_1102_recordtest_opacityisinheritedbutpredicatesandaccessorsremainusable_1() {
    check(
        "RecordTest#opacityIsInheritedButPredicatesAndAccessorsRemainUsable/1",
        "(import (rnrs)) (define base (make-record-type-descriptor 'base #f #f #f #t '#((immutable x)))) (define child (make-record-type-descriptor 'child base #f #f #f '#())) (define p ((record-constructor (make-record-constructor-descriptor child #f #f)) 7)) (list (record? p) ((record-predicate base) p) ((record-accessor base 0) p) (record-type-opaque? child))",
        "write",
        "(#f #t 7 #t)",
    );
}
#[test]
fn java_1103_recordtest_opacityisinheritedbutpredicatesandaccessorsremainusable_2() {
    check(
        "RecordTest#opacityIsInheritedButPredicatesAndAccessorsRemainUsable/2",
        "(import (rnrs)) (define t (make-record-type-descriptor 'hidden #f #f #f #t '#())) (record-rtd ((record-constructor (make-record-constructor-descriptor t #f #f))))",
        "error",
        "assertion",
    );
}
#[test]
fn java_1104_recordtest_opacityisinheritedbutpredicatesandaccessorsremainusable_3() {
    check(
        "RecordTest#opacityIsInheritedButPredicatesAndAccessorsRemainUsable/3",
        "(import (rnrs)) (define t (make-record-type-descriptor 'sealed #f #f #t #f '#())) (make-record-type-descriptor 'child t #f #f #f '#())",
        "error",
        "assertion",
    );
}
#[test]
fn java_1105_recordtest_customprotocolchainstransformargumentsateverylevel_1() {
    check(
        "RecordTest#customProtocolChainsTransformArgumentsAtEveryLevel/1",
        "(import (rnrs)) (define point (make-record-type-descriptor 'point #f #f #f #f '#((mutable x) (immutable y)))) (define color (make-record-type-descriptor 'color point #f #f #f '#((immutable c)))) (define pc (make-record-constructor-descriptor point #f (lambda (p) (lambda (x) (p x (* x 2)))))) (define cc (make-record-constructor-descriptor color pc (lambda (n) (lambda (x c) ((n (+ x 1)) (if c 'BLUE 'RED)))))) (define p ((record-constructor cc) 2 #t)) (list ((record-accessor point 0) p) ((record-accessor point 1) p) ((record-accessor color 0) p))",
        "write",
        "(3 6 BLUE)",
    );
}
#[test]
fn java_1106_recordtest_customprotocolchainstransformargumentsateverylevel_2() {
    check(
        "RecordTest#customProtocolChainsTransformArgumentsAtEveryLevel/2",
        "(import (rnrs)) (define point (make-record-type-descriptor 'point #f #f #f #f '#((mutable x) (immutable y)))) (define color (make-record-type-descriptor 'color point #f #f #f '#((immutable c)))) (make-record-constructor-descriptor color #f (lambda (n) n))",
        "error",
        "assertion",
    );
}
#[test]
fn java_1107_recordtest_customprotocolchainstransformargumentsateverylevel_3() {
    check(
        "RecordTest#customProtocolChainsTransformArgumentsAtEveryLevel/3",
        "(import (rnrs)) (define point (make-record-type-descriptor 'point #f #f #f #f '#((mutable x) (immutable y)))) (define color (make-record-type-descriptor 'color point #f #f #f '#((immutable c)))) (define pc (make-record-constructor-descriptor point #f (lambda (p) p))) (make-record-constructor-descriptor color pc #f)",
        "error",
        "assertion",
    );
}
#[test]
fn java_1108_recordtest_customprotocolchainstransformargumentsateverylevel_4() {
    check(
        "RecordTest#customProtocolChainsTransformArgumentsAtEveryLevel/4",
        "(import (rnrs)) (define point (make-record-type-descriptor 'point #f #f #f #f '#((mutable x) (immutable y)))) (define color (make-record-type-descriptor 'color point #f #f #f '#((immutable c)))) (guard (c ((assertion-violation? c) #t)) (record-constructor (make-record-constructor-descriptor point #f (lambda (p) 3))))",
        "write",
        "#t",
    );
}
#[test]
fn java_1109_recordtest_protocolcallbacksretaincontinuationandexceptionsemantics_1() {
    check(
        "RecordTest#protocolCallbacksRetainContinuationAndExceptionSemantics/1",
        "(import (rnrs)) (define t (make-record-type-descriptor 't #f #f #f #f '#((immutable x)))) (define events '()) (define p (call/cc (lambda (escape) (record-constructor (make-record-constructor-descriptor t #f (lambda (p) (dynamic-wind (lambda () (set! events (cons 'in events))) (lambda () (escape (p 7))) (lambda () (set! events (cons 'out events)))))))))) (list ((record-accessor t 0) p) (guard (c ((assertion-violation? c) #t)) (record-mutator t 0)) (reverse events))",
        "write",
        "(7 #t (in out))",
    );
}
#[test]
fn java_1110_recordtest_syntacticrecordsprovidedefaultandexplicitnames_1() {
    check(
        "RecordTest#syntacticRecordsProvideDefaultAndExplicitNames/1",
        "(import (rnrs)) (define-record-type point (fields (mutable x) y)) (define-record-type (colored new-colored colored?) (parent point) (fields (immutable color get-color))) (define p (new-colored 1 2 'red)) (point-x-set! p 9) (list (point? p) (colored? p) (point-x p) (point-y p) (record-type-field-names (record-type-descriptor point)) (eq? (record-rtd p) (record-type-descriptor colored)))",
        "write",
        "(#t #t 9 2 #(x y) #t)",
    );
}
#[test]
fn java_1111_recordtest_syntacticrecordsprovidedefaultandexplicitnames_2() {
    check(
        "RecordTest#syntacticRecordsProvideDefaultAndExplicitNames/2",
        "(import (rnrs)) (define-record-type point (fields x y)) (define-record-type color (parent point) (fields c) (protocol (lambda (n) (lambda (x) ((n x x) 'red))))) (point-y (make-color 3))",
        "write",
        "3",
    );
}
#[test]
fn java_1112_recordtest_syntacticrecordsprovidedefaultandexplicitnames_3() {
    check(
        "RecordTest#syntacticRecordsProvideDefaultAndExplicitNames/3",
        "(import (rnrs)) (define-record-type bad (sealed #t) (sealed #f))",
        "error",
        "syntax",
    );
}
#[test]
fn java_1113_recordtest_syntacticrecordsprovidedefaultandexplicitnames_4() {
    check(
        "RecordTest#syntacticRecordsProvideDefaultAndExplicitNames/4",
        "(import (rnrs)) (define-record-type bad (fields (mutable x get)))",
        "error",
        "syntax",
    );
}
#[test]
fn java_1114_recordtest_syntacticrecordsprovidedefaultandexplicitnames_5() {
    check(
        "RecordTest#syntacticRecordsProvideDefaultAndExplicitNames/5",
        "(import (rnrs)) (define-record-type bad (fields x) (parent bad))",
        "error",
        "syntax",
    );
}
#[test]
fn java_1115_recordtest_syntacticrecordsprovidedefaultandexplicitnames_6() {
    check(
        "RecordTest#syntacticRecordsProvideDefaultAndExplicitNames/6",
        "(import (rnrs)) (define-record-type bad (fields) (unknown #t))",
        "error",
        "syntax",
    );
}
#[test]
fn java_1116_recordtest_localsyntacticrecordsaregenerativeandrespectscope_1() {
    check(
        "RecordTest#localSyntacticRecordsAreGenerativeAndRespectScope/1",
        "(import (rnrs)) (define (fresh predicate?) (define-record-type item (fields x)) (if predicate? item? (make-item 4))) (define (shared predicate?) (define-record-type item (nongenerative) (fields x)) (if predicate? item? (make-item 4))) (list ((fresh #t) (fresh #f)) ((shared #t) (shared #f)) (let () (define-record-type item (fields x)) (item-x (make-item 4))))",
        "write",
        "(#f #t 4)",
    );
}
#[test]
fn java_1117_recordtest_localsyntacticrecordsaregenerativeandrespectscope_2() {
    check(
        "RecordTest#localSyntacticRecordsAreGenerativeAndRespectScope/2",
        "(import (rnrs)) (let () (define-record-type item (fields x)) (make-item 1)) (make-item 2)",
        "error",
        "compile",
    );
}
#[test]
fn java_1118_recordtest_localsyntacticrecordsaregenerativeandrespectscope_3() {
    check(
        "RecordTest#localSyntacticRecordsAreGenerativeAndRespectScope/3",
        "(import (rnrs)) (define-record-type item) (let ((item 1)) (record-type-descriptor item))",
        "error",
        "compile",
    );
}
#[test]
fn java_1119_recordtest_recordnamesanddescriptorssurvivelibraryexportsandrenaming_1() {
    check(
        "RecordTest#recordNamesAndDescriptorsSurviveLibraryExportsAndRenaming/1",
        "(library (shapes) (export point make-point point-x) (import (rnrs base) (rnrs records syntactic)) (define-record-type point (fields x))) (import (rnrs base) (rnrs records syntactic) (rnrs records inspection) (rename (shapes) (point imported-point))) (define-record-type child (parent imported-point) (fields y)) (list (point-x (make-child 7 8)) (record-type-name (record-type-descriptor imported-point)))",
        "write",
        "(7 point)",
    );
}
#[test]
fn java_1120_recordtest_recordnamesanddescriptorssurvivelibraryexportsandrenaming_2() {
    check(
        "RecordTest#recordNamesAndDescriptorsSurviveLibraryExportsAndRenaming/2",
        "(import (rnrs base) (prefix (rnrs records syntactic) rec:)) (rec:define-record-type point (rec:fields (rec:mutable x))) (define p (make-point 1)) (point-x-set! p 3) (point-x p)",
        "write",
        "3",
    );
}
#[test]
fn java_1121_recordtest_syntacticdescriptorsuseanindependentregistryforeveryevaluation_2() {
    check(
        "RecordTest#syntacticDescriptorsUseAnIndependentRegistryForEveryEvaluation/2",
        "(import (rnrs)) (define-record-type item (nongenerative same-id) (fields x)) (record-type-descriptor item)",
        "write",
        "#<record-type>",
    );
}
#[test]
fn java_1122_recordtest_parentrtdandthreelevelprotocolscomposethroughthevm_1() {
    check(
        "RecordTest#parentRtdAndThreeLevelProtocolsComposeThroughTheVm/1",
        "(import (rnrs)) (define-record-type base (fields a)) (define-record-type middle (parent-rtd (record-type-descriptor base) (record-constructor-descriptor base)) (fields b)) (define-record-type leaf (parent middle) (fields c)) (define item (make-leaf 1 2 3)) (list (base-a item) (middle-b item) (leaf-c item))",
        "write",
        "(1 2 3)",
    );
}
#[test]
fn java_1123_recordtest_parentrtdandthreelevelprotocolscomposethroughthevm_2() {
    check(
        "RecordTest#parentRtdAndThreeLevelProtocolsComposeThroughTheVm/2",
        "(import (rnrs)) (define-record-type base (fields a) (protocol (lambda (p) (lambda (a) (p (+ a 1)))))) (define-record-type middle (parent base) (fields b) (protocol (lambda (n) (lambda (a b) ((n a) (+ b 1)))))) (define-record-type leaf (parent middle) (fields c) (protocol (lambda (n) (lambda (a b c) ((n a b) (+ c 1)))))) (define item (make-leaf 2 3 4)) (list (base-a item) (middle-b item) (leaf-c item))",
        "write",
        "(3 4 5)",
    );
}
#[test]
fn java_1124_recordtest_recordnamesarenotrecursivelyvisibleintheirowninitializers_1() {
    check(
        "RecordTest#recordNamesAreNotRecursivelyVisibleInTheirOwnInitializers/1",
        "(import (rnrs)) (define-record-type item (fields x) (protocol (lambda (p) (lambda () (p (record-type-descriptor item)))))) (make-item)",
        "error",
        "compile",
    );
}
#[test]
fn java_1125_recordtest_recordnamesarenotrecursivelyvisibleintheirowninitializers_2() {
    check(
        "RecordTest#recordNamesAreNotRecursivelyVisibleInTheirOwnInitializers/2",
        "(import (rnrs)) (define-record-type item (sealed #t)) (let () (define-record-type item (fields x) (protocol (lambda (p) (lambda () (p (record-type-sealed? (record-type-descriptor item))))))) (list (item-x (make-item)) (record-type-sealed? (record-type-descriptor item))))",
        "write",
        "(#t #f)",
    );
}
#[test]
fn java_1126_recordtest_recordnamesarenotrecursivelyvisibleintheirowninitializers_3() {
    check(
        "RecordTest#recordNamesAreNotRecursivelyVisibleInTheirOwnInitializers/3",
        "(import (rnrs)) (define-record-type hidden (opaque #t) (sealed #t)) (list (record? (make-hidden)) (hidden? (make-hidden)) (record-type-sealed? (record-type-descriptor hidden)))",
        "write",
        "(#f #t #t)",
    );
}
#[test]
fn java_1127_retainedinputhygienetest_savedbindingcapturescurrentinputafterantimarkcancellation_1()
{
    check(
        "RetainedInputHygieneTest#savedBindingCapturesCurrentInputAfterAntimarkCancellation/1",
        "(import (rnrs)) (let ((x 99)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(let ((old 42)) id)) (begin (set! saved #'id) #'0))))))) (m x) (m x))",
        "write",
        "42",
    );
}
#[test]
fn java_1128_retainedinputhygienetest_savedreferenceiscapturedbycurrentinputbinding_1() {
    check(
        "RetainedInputHygieneTest#savedReferenceIsCapturedByCurrentInputBinding/1",
        "(import (rnrs)) (let ((x 99)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(let ((id 42)) old)) (begin (set! saved #'id) #'0))))))) (m x) (m x))",
        "write",
        "42",
    );
}
#[test]
fn java_1129_retainedinputhygienetest_retainedfreereferencekeepsitsearlierlexicalsubstitution_1() {
    check(
        "RetainedInputHygieneTest#retainedFreeReferenceKeepsItsEarlierLexicalSubstitution/1",
        "(import (rnrs)) (let ((x 42)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'old) (begin (set! saved #'id) #'0))))))) (m x) (let ((x 99)) (m x)))",
        "write",
        "42",
    );
}
#[test]
fn java_1130_retainedinputhygienetest_newlyinsertedbindingoverridesbothearlierlexicalsubstitutions_1()
 {
    check(
        "RetainedInputHygieneTest#newlyInsertedBindingOverridesBothEarlierLexicalSubstitutions/1",
        "(import (rnrs)) (let ((x 10)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(let ((id 42)) old)) (begin (set! saved #'id) #'0))))))) (m x) (let ((x 99)) (m x)))",
        "write",
        "42",
    );
}
#[test]
fn java_1131_retainedinputhygienetest_retainedbindingsalsocapturesyntaxdefinitions_1() {
    check(
        "RetainedInputHygieneTest#retainedBindingsAlsoCaptureSyntaxDefinitions/1",
        "(import (rnrs)) (let ((x 99)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(let-syntax ((old (identifier-syntax 42))) id)) (begin (set! saved #'id) #'0))))))) (m x) (m x))",
        "write",
        "42",
    );
}
#[test]
fn java_1132_retainedinputhygienetest_retainedbindingsalsocapturesyntaxdefinitions_2() {
    check(
        "RetainedInputHygieneTest#retainedBindingsAlsoCaptureSyntaxDefinitions/2",
        "(import (rnrs)) (let ((x 99)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(let () (define-syntax old (identifier-syntax 42)) id)) (begin (set! saved #'id) #'0))))))) (m x) (m x))",
        "write",
        "42",
    );
}
#[test]
fn java_1133_retainedinputhygienetest_retainedbindingsalsocapturepatternvariables_1() {
    check(
        "RetainedInputHygieneTest#retainedBindingsAlsoCapturePatternVariables/1",
        "(import (rnrs)) (syntax->datum (let ((x 99)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(with-syntax ((old #'42)) #'id)) (begin (set! saved #'id) #'0))))))) (m x) (m x)))",
        "write",
        "42",
    );
}
#[test]
fn java_1134_retainedinputhygienetest_retainedcontextsremainavailabletodatumtosyntaxwithanothername_1()
 {
    check(
        "RetainedInputHygieneTest#retainedContextsRemainAvailableToDatumToSyntaxWithAnotherName/1",
        "(import (rnrs)) (let ((y 99)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old (datum->syntax saved 'y))) (with-syntax ((current (datum->syntax #'id 'y))) #'(let ((old 42)) current))) (begin (set! saved #'id) #'0))))))) (m x) (m x))",
        "write",
        "42",
    );
}
#[test]
fn java_1135_retainedinputhygienetest_distinctintroductionmarksarenevermerged_1() {
    check(
        "RetainedInputHygieneTest#distinctIntroductionMarksAreNeverMerged/1",
        "(import (rnrs)) (let ((x 99)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(let ((old 42)) id)) (begin (set! saved #'id) #'0))))))) (define-syntax introduce (syntax-rules () ((_) (m x)))) (m x) (introduce))",
        "write",
        "99",
    );
}
#[test]
fn java_1136_retainedinputhygienetest_retainedinputskeepexistingmarkswhentheiroutermacrointroducesthem_1()
 {
    check(
        "RetainedInputHygieneTest#retainedInputsKeepExistingMarksWhenTheirOuterMacroIntroducesThem/1",
        "(import (rnrs)) (define-syntax introduce (syntax-rules () ((_) (let ((x 99)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(let ((old 42)) id)) (begin (set! saved #'id) #'0))))))) (m x) (m x))))) (introduce)",
        "write",
        "42",
    );
}
#[test]
fn java_1137_retainedinputhygienetest_savedfreesyntaxkeepsitsearliersubstitution_1() {
    check(
        "RetainedInputHygieneTest#savedFreeSyntaxKeepsItsEarlierSubstitution/1",
        "(import (rnrs)) (let-syntax ((x (identifier-syntax 42))) (let () (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'old) (begin (set! saved #'id) #'0))))))) (m x) (let-syntax ((x (identifier-syntax 99))) (m x))))",
        "write",
        "42",
    );
}
#[test]
fn java_1138_retainedinputhygienetest_savedrecordnameskeeptheirearlierdescriptor_1() {
    check(
        "RetainedInputHygieneTest#savedRecordNamesKeepTheirEarlierDescriptor/1",
        "(import (rnrs)) (let () (define-record-type (x make-x x?) (fields)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(record-type-descriptor old)) (begin (set! saved #'id) #'0))))))) (m x) (let ((original (record-type-descriptor x))) (let () (define-record-type (x make-y y?) (fields)) (eq? original (m x)))))",
        "write",
        "#t",
    );
}
#[test]
fn java_1139_retainedinputhygienetest_insertedrecorddefinitioncapturestheequivalentcurrentname_1() {
    check(
        "RetainedInputHygieneTest#insertedRecordDefinitionCapturesTheEquivalentCurrentName/1",
        "(import (rnrs)) (let ((x 99)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(let () (define-record-type (old make-r r?) (fields)) (eq? (record-type-descriptor old) (record-type-descriptor id)))) (begin (set! saved #'id) #'0))))))) (m x) (m x))",
        "write",
        "#t",
    );
}
#[test]
fn java_1140_retainedinputhygienetest_savedassignmentmodifiesitsearliercellonly_1() {
    check(
        "RetainedInputHygieneTest#savedAssignmentModifiesItsEarlierCellOnly/1",
        "(import (rnrs)) (let ((x 1)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(set! old 42)) (begin (set! saved #'id) #'0))))))) (m x) (let ((get (lambda () x))) (let ((x 99)) (m x) (list (get) x))))",
        "write",
        "(42 99)",
    );
}
#[test]
fn java_1141_retainedinputhygienetest_alatermacrocanrenamethepreservedcontextwithoutlosingitssubstitutions_1()
 {
    check(
        "RetainedInputHygieneTest#aLaterMacroCanRenameThePreservedContextWithoutLosingItsSubstitutions/1",
        "(import (rnrs)) (let ((y 42)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(rename old)) (begin (set! saved #'id) #'0))))))) (define-syntax rename (lambda (stx) (syntax-case stx () ((_ template) (datum->syntax #'template 'y))))) (m x) (let ((y 99)) (m x)))",
        "write",
        "42",
    );
}
#[test]
fn java_1142_retainedinputhygienetest_alatermacrocanrenamethepreservedcontextwithoutlosingitssubstitutions_2()
 {
    check(
        "RetainedInputHygieneTest#aLaterMacroCanRenameThePreservedContextWithoutLosingItsSubstitutions/2",
        "(import (rnrs)) (let ((y 1)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(let-syntax ((y (identifier-syntax 42))) (rename old))) (begin (set! saved #'id) #'0))))))) (define-syntax rename (lambda (stx) (syntax-case stx () ((_ template) (datum->syntax #'template 'y))))) (m x) (let ((y 99)) (m x)))",
        "write",
        "1",
    );
}
#[test]
fn java_1143_retainedinputhygienetest_librarytransformerandevalshareretainedinputstate_1() {
    check(
        "RetainedInputHygieneTest#libraryTransformerAndEvalShareRetainedInputState/1",
        "(library (retained inputs) (export m) (import (rnrs)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(let ((old 42)) id)) (begin (set! saved #'id) #'0))))))) )\n(import (rnrs) (rnrs eval) (retained inputs)) (m x) (eval '(m x) (environment '(rnrs) '(retained inputs)))",
        "write",
        "42",
    );
}
#[test]
fn java_1144_retainedinputhygienetest_retainednamescannotredefineimportedbindingsinanydeclarationshape_1()
 {
    check(
        "RetainedInputHygieneTest#retainedNamesCannotRedefineImportedBindingsInAnyDeclarationShape/1 [输入 1]",
        "(import (rnrs)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(begin (define old 42))) (begin (set! saved #'id) #'0))))))) (m list) (m list)",
        "error_any",
        "",
    );
    check(
        "RetainedInputHygieneTest#retainedNamesCannotRedefineImportedBindingsInAnyDeclarationShape/1 [输入 2]",
        "(import (rnrs)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(begin (define (old) 42))) (begin (set! saved #'id) #'0))))))) (m list) (m list)",
        "error_any",
        "",
    );
    check(
        "RetainedInputHygieneTest#retainedNamesCannotRedefineImportedBindingsInAnyDeclarationShape/1 [输入 3]",
        "(import (rnrs)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(begin (define-syntax old (identifier-syntax 42)))) (begin (set! saved #'id) #'0))))))) (m list) (m list)",
        "error_any",
        "",
    );
    check(
        "RetainedInputHygieneTest#retainedNamesCannotRedefineImportedBindingsInAnyDeclarationShape/1 [输入 4]",
        "(import (rnrs)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(begin (define-record-type (old make-r r?) (fields)))) (begin (set! saved #'id) #'0))))))) (m list) (m list)",
        "error_any",
        "",
    );
    check(
        "RetainedInputHygieneTest#retainedNamesCannotRedefineImportedBindingsInAnyDeclarationShape/1 [输入 5]",
        "(import (rnrs)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(begin (define-enumeration old (red) colors))) (begin (set! saved #'id) #'0))))))) (m list) (m list)",
        "error_any",
        "",
    );
}
#[test]
fn java_1145_shortestdecimaltest_writedisplayandnumbertostringuseonedecimalcontract_1() {
    check(
        "ShortestDecimalTest#writeDisplayAndNumberToStringUseOneDecimalContract/1",
        "(import (rnrs)) (list (number->string 1e23) (call-with-string-output-port (lambda (p) (write 1e23 p))) (call-with-string-output-port (lambda (p) (display 1e23 p))) (number->string 128.0 10 1))",
        "write",
        "(\"1.0E23\" \"1.0E23\" \"1.0E23\" \"100.0|1\")",
    );
}
#[test]
fn java_1146_sortingcontracttest_emptysingletonandalreadysortedinputspreserveelementsandinput_1() {
    check(
        "SortingContractTest#emptySingletonAndAlreadySortedInputsPreserveElementsAndInput/1",
        "(import (rnrs) (rnrs eval)) (define v (vector)) (define x (cons 1 2)) (define xs (list x)) (define vx (vector x)) (vector-sort! < v) (list (list-sort < '()) (vector-sort < '#()) v (list-sort < '(1)) (vector-sort < '#(1)) (list-sort < '(1 2 3)) (vector-sort < '#(1 2 3)) (eq? x (car (list-sort (lambda (a b) #f) xs))) (eq? x (vector-ref (vector-sort (lambda (a b) #f) vx) 0)))",
        "write",
        "(() #() #() (1) #(1) (1 2 3) #(1 2 3) #t #t)",
    );
}
#[test]
fn java_1147_sortingcontracttest_invalidcallsraiseassertionswithoutskippinglateargumentchecks_1() {
    check(
        "SortingContractTest#invalidCallsRaiseAssertionsWithoutSkippingLateArgumentChecks/1 [输入 1]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (list-sort) #f)",
        "write",
        "#t",
    );
    check(
        "SortingContractTest#invalidCallsRaiseAssertionsWithoutSkippingLateArgumentChecks/1 [输入 2]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (list-sort <) #f)",
        "write",
        "#t",
    );
    check(
        "SortingContractTest#invalidCallsRaiseAssertionsWithoutSkippingLateArgumentChecks/1 [输入 3]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (list-sort < '() '()) #f)",
        "write",
        "#t",
    );
    check(
        "SortingContractTest#invalidCallsRaiseAssertionsWithoutSkippingLateArgumentChecks/1 [输入 4]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (vector-sort <) #f)",
        "write",
        "#t",
    );
    check(
        "SortingContractTest#invalidCallsRaiseAssertionsWithoutSkippingLateArgumentChecks/1 [输入 5]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (vector-sort! <) #f)",
        "write",
        "#t",
    );
    check(
        "SortingContractTest#invalidCallsRaiseAssertionsWithoutSkippingLateArgumentChecks/1 [输入 6]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (vector-sort! < '#() #f) #f)",
        "write",
        "#t",
    );
    check(
        "SortingContractTest#invalidCallsRaiseAssertionsWithoutSkippingLateArgumentChecks/1 [输入 7]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (list-sort #f '()) #f)",
        "write",
        "#t",
    );
    check(
        "SortingContractTest#invalidCallsRaiseAssertionsWithoutSkippingLateArgumentChecks/1 [输入 8]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (vector-sort #f '#()) #f)",
        "write",
        "#t",
    );
    check(
        "SortingContractTest#invalidCallsRaiseAssertionsWithoutSkippingLateArgumentChecks/1 [输入 9]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (vector-sort! #f (vector)) #f)",
        "write",
        "#t",
    );
    check(
        "SortingContractTest#invalidCallsRaiseAssertionsWithoutSkippingLateArgumentChecks/1 [输入 10]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (list-sort < '(1 . 2)) #f)",
        "write",
        "#t",
    );
    check(
        "SortingContractTest#invalidCallsRaiseAssertionsWithoutSkippingLateArgumentChecks/1 [输入 11]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (vector-sort < '()) #f)",
        "write",
        "#t",
    );
    check(
        "SortingContractTest#invalidCallsRaiseAssertionsWithoutSkippingLateArgumentChecks/1 [输入 12]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (vector-sort! < '()) #f)",
        "write",
        "#t",
    );
    check(
        "SortingContractTest#invalidCallsRaiseAssertionsWithoutSkippingLateArgumentChecks/1 [输入 13]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (list-sort (lambda (x) #t) '(2 1)) #f)",
        "write",
        "#t",
    );
    check(
        "SortingContractTest#invalidCallsRaiseAssertionsWithoutSkippingLateArgumentChecks/1 [输入 14]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (vector-sort (lambda (x y) (values)) '#(2 1)) #f)",
        "write",
        "#t",
    );
    check(
        "SortingContractTest#invalidCallsRaiseAssertionsWithoutSkippingLateArgumentChecks/1 [输入 15]",
        "(import (rnrs) (rnrs eval)) (guard (c ((assertion-violation? c) #t)) (vector-sort! < '#(2 1)) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_1148_sortingcontracttest_resultvectorsaremutableanddonotaliasunsortedinputs_1() {
    check(
        "SortingContractTest#resultVectorsAreMutableAndDoNotAliasUnsortedInputs/1",
        "(import (rnrs) (rnrs eval)) (define original (vector 2 1)) (define sorted (vector-sort < original)) (vector-set! sorted 0 99) (list original sorted (vector-sort > '#(1 3 2)) (vector-sort < '#(3 1 2)))",
        "write",
        "(#(2 1) #(99 2) #(3 2 1) #(1 2 3))",
    );
}
#[test]
fn java_1149_sortingcontracttest_comparatorfailuresandescapesusethecallersdynamicenvironment_1() {
    check(
        "SortingContractTest#comparatorFailuresAndEscapesUseTheCallersDynamicEnvironment/1 [输入 1]",
        "(import (rnrs) (rnrs eval)) (define (cmp x y) (raise 'sentinel)) (guard (c ((eq? c 'sentinel) 42)) (list-sort cmp '(2 1)))",
        "write",
        "42",
    );
    check(
        "SortingContractTest#comparatorFailuresAndEscapesUseTheCallersDynamicEnvironment/1 [输入 2]",
        "(import (rnrs) (rnrs eval)) (define (cmp x y) (raise 'sentinel)) (guard (c ((eq? c 'sentinel) 42)) (vector-sort cmp '#(2 1)))",
        "write",
        "42",
    );
    check(
        "SortingContractTest#comparatorFailuresAndEscapesUseTheCallersDynamicEnvironment/1 [输入 3]",
        "(import (rnrs) (rnrs eval)) (define (cmp x y) (raise 'sentinel)) (guard (c ((eq? c 'sentinel) 42)) (vector-sort! cmp (vector 2 1)))",
        "write",
        "42",
    );
}
#[test]
fn java_1150_sortingcontracttest_comparatorfailuresandescapesusethecallersdynamicenvironment_2() {
    check(
        "SortingContractTest#comparatorFailuresAndEscapesUseTheCallersDynamicEnvironment/2 [输入 1]",
        "(import (rnrs) (rnrs eval)) (call/cc (lambda (escape) (let ((cmp (lambda (x y) (escape 42)))) (list-sort cmp '(2 1)))))",
        "write",
        "42",
    );
    check(
        "SortingContractTest#comparatorFailuresAndEscapesUseTheCallersDynamicEnvironment/2 [输入 2]",
        "(import (rnrs) (rnrs eval)) (call/cc (lambda (escape) (let ((cmp (lambda (x y) (escape 42)))) (vector-sort cmp '#(2 1)))))",
        "write",
        "42",
    );
    check(
        "SortingContractTest#comparatorFailuresAndEscapesUseTheCallersDynamicEnvironment/2 [输入 3]",
        "(import (rnrs) (rnrs eval)) (call/cc (lambda (escape) (let ((cmp (lambda (x y) (escape 42)))) (vector-sort! cmp (vector 2 1)))))",
        "write",
        "42",
    );
}
#[test]
fn java_1151_sortingcontracttest_continuationreentrydoesnotmutateanearliernondestructiveresult_1() {
    check(
        "SortingContractTest#continuationReentryDoesNotMutateAnEarlierNonDestructiveResult/1 [输入 1]",
        "(import (rnrs) (rnrs mutable-pairs)) (define saved #f) (define first #f) (define again #f) (define (less? x y) (if saved (< x y) (call/cc (lambda (k) (set! saved k) (< x y))))) (let ((result (list-sort less? '(3 1 2)))) (if again first (begin (set! first result) (set-car! first 99) (set! again #t) (saved #f))))",
        "write",
        "(99 2 3)",
    );
    check(
        "SortingContractTest#continuationReentryDoesNotMutateAnEarlierNonDestructiveResult/1 [输入 2]",
        "(import (rnrs)) (define saved #f) (define first #f) (define again #f) (define (less? x y) (if saved (< x y) (call/cc (lambda (k) (set! saved k) (< x y))))) (let ((result (vector-sort less? '#(3 1 2)))) (if again first (begin (set! first result) (vector-set! first 0 99) (set! again #t) (saved #f))))",
        "write",
        "#(99 2 3)",
    );
}
#[test]
fn java_1152_sourceidentitytest_readercompileandvmerrorsretainthesourcerevisionafterlaterreads_2() {
    check(
        "SourceIdentityTest#readerCompileAndVmErrorsRetainTheSourceRevisionAfterLaterReads/2",
        "(if)",
        "error_any",
        "",
    );
}
#[test]
fn java_1153_sourceidentitytest_readercompileandvmerrorsretainthesourcerevisionafterlaterreads_3() {
    check(
        "SourceIdentityTest#readerCompileAndVmErrorsRetainTheSourceRevisionAfterLaterReads/3",
        "(car 1)",
        "error_any",
        "",
    );
}
#[test]
fn java_1154_sourceidentitytest_exportedmacroerrorsidentifytheirdefininglibrarytext_1() {
    check(
        "SourceIdentityTest#exportedMacroErrorsIdentifyTheirDefiningLibraryText/1",
        "(library (bad) (export fail) (import (rnrs)) (define-syntax fail (identifier-syntax (car 1))))\n(import (rnrs) (bad)) fail",
        "error_any",
        "",
    );
}
#[test]
fn java_1155_specializednumericcontracttest_fixnummetadatapredicatesandcomparisonscovertheentireclosedrange_1()
 {
    check(
        "SpecializedNumericContractTest#fixnumMetadataPredicatesAndComparisonsCoverTheEntireClosedRange/1",
        "(import (rnrs)) (list (fixnum-width) (least-fixnum) (greatest-fixnum) (fixnum? (least-fixnum)) (fixnum? (greatest-fixnum)) (fixnum? (- (least-fixnum) 1)) (fixnum? (+ (greatest-fixnum) 1)) (fixnum? 1.0) (fixnum? #f))",
        "write",
        "(61 -1152921504606846976 1152921504606846975 #t #t #f #f #f #f)",
    );
}
#[test]
fn java_1156_specializednumericcontracttest_fixnummetadatapredicatesandcomparisonscovertheentireclosedrange_8()
 {
    check(
        "SpecializedNumericContractTest#fixnumMetadataPredicatesAndComparisonsCoverTheEntireClosedRange/8",
        "(import (rnrs)) (list (fx=? 2 2 2) (fx<? -3 0 8) (fx>? 8 0 -3) (fx<=? 0 0 8) (fx>=? 8 0 0) (fx<? 8 0 -3) (fx=? 2 2 3) (fxmin 8 0 -3) (fxmax 8 0 -3))",
        "write",
        "(#t #t #t #t #t #f #f -3 8)",
    );
}
#[test]
fn java_1157_specializednumericcontracttest_fixnumarithmeticandallcarryvariantsmatchindependentmodularreconstruction_14()
 {
    check(
        "SpecializedNumericContractTest#fixnumArithmeticAndAllCarryVariantsMatchIndependentModularReconstruction/14",
        "(import (rnrs)) (list (fx- -4) (fx- 4))",
        "write",
        "(4 -4)",
    );
}
#[test]
fn java_1158_specializednumericcontracttest_fixnumlogicfieldsandshiftskeepsignbitandoutsidebits_17()
{
    check(
        "SpecializedNumericContractTest#fixnumLogicFieldsAndShiftsKeepSignBitAndOutsideBits/17",
        "(import (rnrs)) (list (fxand) (fxior) (fxxor) (fxnot 42) (fxand -42 77 255) (fxior 42 77) (fxxor -42 77) (fxif 42 77 -1) (fxbit-count -42) (fxlength -42) (fxfirst-bit-set -40))",
        "write",
        "(-1 0 0 -43 68 111 -101 -35 -4 6 3)",
    );
}
#[test]
fn java_1159_specializednumericcontracttest_fixnumlogicfieldsandshiftskeepsignbitandoutsidebits_18()
{
    check(
        "SpecializedNumericContractTest#fixnumLogicFieldsAndShiftsKeepSignBitAndOutsideBits/18",
        "(import (rnrs)) (list (fxbit-set? -42 60) (fxbit-set? 42 60) (fxcopy-bit 0 60 1) (fxcopy-bit -1 60 0) (fxbit-field -42 1 6) (fxcopy-bit-field -42 1 5 3) (fxrotate-bit-field 42 1 5 1) (fxreverse-bit-field 42 1 5) (fxbit-field -42 5 5) (fxcopy-bit-field -42 5 5 0) (fxreverse-bit-field -42 5 5))",
        "write",
        "(#t #f -1152921504606846976 1152921504606846975 11 -58 52 52 0 -42 -42)",
    );
}
#[test]
fn java_1160_specializednumericcontracttest_fixnumdomainerrorsandunrepresentableresultsremaindifferentconditions_2()
 {
    check(
        "SpecializedNumericContractTest#fixnumDomainErrorsAndUnrepresentableResultsRemainDifferentConditions/2 [输入 1]",
        "(import (rnrs)) (guard (c ((implementation-restriction-violation? c) (not (assertion-violation? c))) (else #f)) (fx+ (greatest-fixnum) 1) #f)",
        "write",
        "#t",
    );
    check(
        "SpecializedNumericContractTest#fixnumDomainErrorsAndUnrepresentableResultsRemainDifferentConditions/2 [输入 2]",
        "(import (rnrs)) (guard (c ((implementation-restriction-violation? c) (not (assertion-violation? c))) (else #f)) (fx- (least-fixnum)) #f)",
        "write",
        "#t",
    );
    check(
        "SpecializedNumericContractTest#fixnumDomainErrorsAndUnrepresentableResultsRemainDifferentConditions/2 [输入 3]",
        "(import (rnrs)) (guard (c ((implementation-restriction-violation? c) (not (assertion-violation? c))) (else #f)) (fx* (least-fixnum) -1) #f)",
        "write",
        "#t",
    );
    check(
        "SpecializedNumericContractTest#fixnumDomainErrorsAndUnrepresentableResultsRemainDifferentConditions/2 [输入 4]",
        "(import (rnrs)) (guard (c ((implementation-restriction-violation? c) (not (assertion-violation? c))) (else #f)) (fxdiv (least-fixnum) -1) #f)",
        "write",
        "#t",
    );
    check(
        "SpecializedNumericContractTest#fixnumDomainErrorsAndUnrepresentableResultsRemainDifferentConditions/2 [输入 5]",
        "(import (rnrs)) (guard (c ((implementation-restriction-violation? c) (not (assertion-violation? c))) (else #f)) (fxdiv0-and-mod0 (least-fixnum) -1) #f)",
        "write",
        "#t",
    );
    check(
        "SpecializedNumericContractTest#fixnumDomainErrorsAndUnrepresentableResultsRemainDifferentConditions/2 [输入 6]",
        "(import (rnrs)) (guard (c ((implementation-restriction-violation? c) (not (assertion-violation? c))) (else #f)) (fxarithmetic-shift-left 1 60) #f)",
        "write",
        "#t",
    );
}
#[test]
fn java_1161_specializednumericcontracttest_flonumpredicatescomparisonsandminmaxhandleallieeeclasses_1()
 {
    check(
        "SpecializedNumericContractTest#flonumPredicatesComparisonsAndMinMaxHandleAllIeeeClasses/1",
        "(import (rnrs)) (list (flonum? 1) (flonum? 1.0) (flonum? #f) (fl=? 0.0 -0.0) (fl<? 0.0 -0.0) (fl=? +nan.0 +nan.0) (fl>=? +nan.0 1.0) (flpositive? +nan.0) (flinteger? -0.0) (flzero? -0.0) (flodd? -3.0) (flnegative? -0.0) (fleven? 1e20) (flinfinite? +inf.0))",
        "write",
        "(#f #t #f #t #f #f #f #f #t #t #t #f #t #t)",
    );
}
#[test]
fn java_1162_specializednumericcontracttest_flonumpredicatescomparisonsandminmaxhandleallieeeclasses_2()
 {
    check(
        "SpecializedNumericContractTest#flonumPredicatesComparisonsAndMinMaxHandleAllIeeeClasses/2",
        "(import (rnrs)) (list (fl<? -1.0 0.0 1.0) (fl>? 1.0 0.0 -1.0) (fl<=? 0.0 0.0 1.0) (fl>=? 1.0 0.0 0.0) (flinteger? +inf.0) (flfinite? 1.0) (flfinite? +nan.0) (flnan? +inf.0))",
        "write",
        "(#t #t #t #t #f #t #f #f)",
    );
}
#[test]
fn java_1163_specializednumericcontracttest_conversionssupportexactrationalsandrejectnonrealornonfixnuminputs_1()
 {
    check(
        "SpecializedNumericContractTest#conversionsSupportExactRationalsAndRejectNonRealOrNonFixnumInputs/1",
        "(import (rnrs)) (list (real->flonum 1/2) (fixnum->flonum 3) (real->flonum 1) (real->flonum -0.0) (real->flonum +inf.0) (real->flonum +nan.0))",
        "write",
        "(0.5 3.0 1.0 -0.0 +inf.0 +nan.0)",
    );
}
#[test]
fn java_1164_standardlisttest_mapandforeachusetheschemecallpath_1() {
    check(
        "StandardListTest#mapAndForEachUseTheSchemeCallPath/1",
        "(map + '(1 2 3) '(10 20 30))",
        "write",
        "(11 22 33)",
    );
}
#[test]
fn java_1165_standardlisttest_mapandforeachusetheschemecallpath_2() {
    check(
        "StandardListTest#mapAndForEachUseTheSchemeCallPath/2",
        "(define log '()) (for-each (lambda (x) (set! log (cons x log)) (values)) '(1 2 3)) log",
        "write",
        "(3 2 1)",
    );
}
#[test]
fn java_1166_standardlisttest_mapandforeachusetheschemecallpath_3() {
    check(
        "StandardListTest#mapAndForEachUseTheSchemeCallPath/3",
        "(call/cc (lambda (escape) (map (lambda (x) (if (= x 2) (escape 'escaped) x)) '(1 2 3))))",
        "write",
        "escaped",
    );
}
#[test]
fn java_1167_standardlisttest_mapandforeachusetheschemecallpath_4() {
    check(
        "StandardListTest#mapAndForEachUseTheSchemeCallPath/4",
        "(guard (c ((assertion-violation? c) #t)) (map + '(1) '(1 2)))",
        "write",
        "#t",
    );
}
#[test]
fn java_1168_standardlisttest_mapandforeachusetheschemecallpath_5() {
    check(
        "StandardListTest#mapAndForEachUseTheSchemeCallPath/5",
        "(guard (c ((assertion-violation? c) #t)) (map #f '()))",
        "write",
        "#t",
    );
}
#[test]
fn java_1169_standardlisttest_predicatetraversalsshortcircuitandreturnlastvaluesintailposition_1() {
    check(
        "StandardListTest#predicateTraversalsShortCircuitAndReturnLastValuesInTailPosition/1",
        "(list (for-all values '()) (exists values '()) (for-all values '(1 2 3)) (exists (lambda (x) (and (= x 2) x)) '(1 2 3)))",
        "write",
        "(#t #f 3 2)",
    );
}
#[test]
fn java_1170_standardlisttest_predicatetraversalsshortcircuitandreturnlastvaluesintailposition_2() {
    check(
        "StandardListTest#predicateTraversalsShortCircuitAndReturnLastValuesInTailPosition/2",
        "(for-all (lambda (x) (values 1 2)) '(1))",
        "value_count",
        "2",
    );
}
#[test]
fn java_1171_standardlisttest_predicatetraversalsshortcircuitandreturnlastvaluesintailposition_3() {
    check(
        "StandardListTest#predicateTraversalsShortCircuitAndReturnLastValuesInTailPosition/3",
        "(exists (lambda (x) (values)) '(1))",
        "value_count",
        "0",
    );
}
#[test]
fn java_1172_standardlisttest_predicatetraversalsshortcircuitandreturnlastvaluesintailposition_4() {
    check(
        "StandardListTest#predicateTraversalsShortCircuitAndReturnLastValuesInTailPosition/4",
        "(filter even? '(1 2 3 4))",
        "write",
        "(2 4)",
    );
}
#[test]
fn java_1173_standardlisttest_predicatetraversalsshortcircuitandreturnlastvaluesintailposition_5() {
    check(
        "StandardListTest#predicateTraversalsShortCircuitAndReturnLastValuesInTailPosition/5",
        "(call-with-values (lambda () (partition even? '(1 2 3 4))) list)",
        "write",
        "((2 4) (1 3))",
    );
}
#[test]
fn java_1174_standardlisttest_predicatetraversalsshortcircuitandreturnlastvaluesintailposition_6() {
    check(
        "StandardListTest#predicateTraversalsShortCircuitAndReturnLastValuesInTailPosition/6",
        "(find odd? '(2 4 3 5))",
        "write",
        "3",
    );
}
#[test]
fn java_1175_standardlisttest_foldsrespectaccumulatororder_1() {
    check(
        "StandardListTest#foldsRespectAccumulatorOrder/1",
        "(fold-left list 0 '(1 2 3) '(4 5 6))",
        "write",
        "(((0 1 4) 2 5) 3 6)",
    );
}
#[test]
fn java_1176_standardlisttest_foldsrespectaccumulatororder_2() {
    check(
        "StandardListTest#foldsRespectAccumulatorOrder/2",
        "(fold-right list 0 '(1 2 3) '(4 5 6))",
        "write",
        "(1 4 (2 5 (3 6 0)))",
    );
}
#[test]
fn java_1177_standardlisttest_foldsrespectaccumulatororder_3() {
    check(
        "StandardListTest#foldsRespectAccumulatorOrder/3",
        "(fold-left + 0 (do ((n 10000 (- n 1)) (xs '() (cons n xs))) ((= n 0) xs)))",
        "write",
        "50005000",
    );
}
#[test]
fn java_1178_standardlisttest_searchingretainsoriginalidentityandremovalpreservesorder_1() {
    check(
        "StandardListTest#searchingRetainsOriginalIdentityAndRemovalPreservesOrder/1",
        "(define xs (list 1 2 3)) (eq? (memp even? xs) (cdr xs))",
        "write",
        "#t",
    );
}
#[test]
fn java_1179_standardlisttest_searchingretainsoriginalidentityandremovalpreservesorder_2() {
    check(
        "StandardListTest#searchingRetainsOriginalIdentityAndRemovalPreservesOrder/2",
        "(assp (lambda (key) (eq? key 'b)) '((a . 1) (b . 2)))",
        "write",
        "(b . 2)",
    );
}
#[test]
fn java_1180_standardlisttest_searchingretainsoriginalidentityandremovalpreservesorder_3() {
    check(
        "StandardListTest#searchingRetainsOriginalIdentityAndRemovalPreservesOrder/3",
        "(remove 2 '(1 2 3 2 1))",
        "write",
        "(1 3 1)",
    );
}
#[test]
fn java_1181_standardlisttest_searchingretainsoriginalidentityandremovalpreservesorder_4() {
    check(
        "StandardListTest#searchingRetainsOriginalIdentityAndRemovalPreservesOrder/4",
        "(cons* 1 2 3)",
        "write",
        "(1 2 . 3)",
    );
}
#[test]
fn java_1182_standardlisttest_searchingretainsoriginalidentityandremovalpreservesorder_5() {
    check(
        "StandardListTest#searchingRetainsOriginalIdentityAndRemovalPreservesOrder/5",
        "(cons* 3)",
        "write",
        "3",
    );
}
#[test]
fn java_1183_standardlisttest_vectorandstringtraversalsusescalarcharacters_1() {
    check(
        "StandardListTest#vectorAndStringTraversalsUseScalarCharacters/1",
        "(vector-map + '#(1 2) '#(10 20))",
        "write",
        "#(11 22)",
    );
}
#[test]
fn java_1184_standardlisttest_vectorandstringtraversalsusescalarcharacters_2() {
    check(
        "StandardListTest#vectorAndStringTraversalsUseScalarCharacters/2",
        "(define xs '()) (string-for-each (lambda (c) (set! xs (cons (char->integer c) xs))) \"A\\x1f600;B\") xs",
        "write",
        "(66 128512 65)",
    );
}
#[test]
fn java_1185_standardlisttest_vectorandstringtraversalsusescalarcharacters_3() {
    check(
        "StandardListTest#vectorAndStringTraversalsUseScalarCharacters/3",
        "(define n 0) (vector-for-each (lambda (x) (set! n (+ n x))) '#(1 2)) n",
        "write",
        "3",
    );
}
#[test]
fn java_1186_standardlisttest_sortingisstableanddoesnotmutatethesource_1() {
    check(
        "StandardListTest#sortingIsStableAndDoesNotMutateTheSource/1",
        "(list-sort (lambda (a b) (< (car a) (car b))) '((2 a) (1 b) (2 c) (1 d)))",
        "write",
        "((1 b) (1 d) (2 a) (2 c))",
    );
}
#[test]
fn java_1187_standardlisttest_sortingisstableanddoesnotmutatethesource_2() {
    check(
        "StandardListTest#sortingIsStableAndDoesNotMutateTheSource/2",
        "(define xs (vector 3 1 2)) (list (vector-sort < xs) xs)",
        "write",
        "(#(1 2 3) #(3 1 2))",
    );
}
#[test]
fn java_1188_standardlisttest_sortingisstableanddoesnotmutatethesource_3() {
    check(
        "StandardListTest#sortingIsStableAndDoesNotMutateTheSource/3",
        "(define xs (vector 3 1 2)) (vector-sort! < xs) xs",
        "write",
        "#(1 2 3)",
    );
}
#[test]
fn java_1189_standardlisttest_sortingisstableanddoesnotmutatethesource_4() {
    check(
        "StandardListTest#sortingIsStableAndDoesNotMutateTheSource/4",
        "(call/cc (lambda (escape) (list-sort (lambda (a b) (escape 'stop)) '(3 2 1))))",
        "write",
        "stop",
    );
}
#[test]
fn java_1190_standardlisttest_privatestandardlibrarybindingscannotbechangedfromusercode_1() {
    check(
        "StandardListTest#privateStandardLibraryBindingsCannotBeChangedFromUserCode/1",
        "(define car #f) (define cdr #f) (define reverse #f) (map (lambda (x) x) '(1 2 3))",
        "write",
        "(1 2 3)",
    );
}
#[test]
fn java_1191_standardlisttest_privatestandardlibrarybindingscannotbechangedfromusercode_2() {
    check(
        "StandardListTest#privateStandardLibraryBindingsCannotBeChangedFromUserCode/2",
        "%heads",
        "error",
        "unbound",
    );
}
#[test]
fn java_1192_standardlisttest_privatestandardlibrarybindingscannotbechangedfromusercode_3() {
    check(
        "StandardListTest#privateStandardLibraryBindingsCannotBeChangedFromUserCode/3",
        "%heads",
        "error_any",
        "",
    );
}
#[test]
fn java_1193_standardlisttest_privatestandardlibrarybindingscannotbechangedfromusercode_4() {
    check(
        "StandardListTest#privateStandardLibraryBindingsCannotBeChangedFromUserCode/4",
        "(list-sort < '(2 1))",
        "write",
        "(1 2)",
    );
}
#[test]
fn java_1194_syntaxbodytest_officiallocalsyntaxdefinitionsplicesintoitscontainingbody_1() {
    check(
        "SyntaxBodyTest#officialLocalSyntaxDefinitionSplicesIntoItsContainingBody/1",
        "(import (rnrs)) (let () (let-syntax ((def (syntax-rules () ((_ stuff ...) (define stuff ...))))) (def foo 42)) foo)",
        "write",
        "42",
    );
}
#[test]
fn java_1195_syntaxbodytest_officiallocalsyntaxdefinitionsplicesintoitscontainingbody_2() {
    check(
        "SyntaxBodyTest#officialLocalSyntaxDefinitionSplicesIntoItsContainingBody/2",
        "(import (rnrs)) (let () (let-syntax ()) 5)",
        "write",
        "5",
    );
}
#[test]
fn java_1196_syntaxbodytest_spliceddefinitionssharethecompletebodyregionandinitializeinorder_1() {
    check(
        "SyntaxBodyTest#splicedDefinitionsShareTheCompleteBodyRegionAndInitializeInOrder/1",
        "(import (rnrs)) (let () (define (read) x) (let-syntax ((def (syntax-rules () ((_ name value) (define name value))))) (def x 42)) (define y (+ (read) 1)) (list (read) y))",
        "write",
        "(42 43)",
    );
}
#[test]
fn java_1197_syntaxbodytest_alocalmacrobindingdoesnotescapethesplicedbody_1() {
    check(
        "SyntaxBodyTest#aLocalMacroBindingDoesNotEscapeTheSplicedBody/1",
        "(import (rnrs)) (define-syntax m (syntax-rules () ((_) 'outer))) (let () (let-syntax ((m (syntax-rules () ((_) 42)))) (define x (m))) (list x (m)))",
        "write",
        "(42 outer)",
    );
}
#[test]
fn java_1198_syntaxbodytest_asplicedsyntaxdefinitioncanretainitsprivatelocalmacro_1() {
    check(
        "SyntaxBodyTest#aSplicedSyntaxDefinitionCanRetainItsPrivateLocalMacro/1",
        "(import (rnrs)) (let () (let-syntax ((private (syntax-rules () ((_) 42)))) (define-syntax public (syntax-rules () ((_) (private))))) (public))",
        "write",
        "42",
    );
}
#[test]
fn java_1199_syntaxbodytest_officialrecursiveandnonrecursivetemplatesusedifferentenvironments_1() {
    check(
        "SyntaxBodyTest#officialRecursiveAndNonrecursiveTemplatesUseDifferentEnvironments/1",
        "(import (rnrs)) (list (let ((f (lambda (x) (+ x 1)))) (let-syntax ((f (syntax-rules () ((_ x) x))) (g (syntax-rules () ((_ x) (f x))))) (list (f 1) (g 1)))) (let ((f (lambda (x) (+ x 1)))) (letrec-syntax ((f (syntax-rules () ((_ x) x))) (g (syntax-rules () ((_ x) (f x))))) (list (f 1) (g 1)))))",
        "write",
        "((1 2) (1 1))",
    );
}
#[test]
fn java_1200_syntaxbodytest_officialrecursiveandnonrecursivetemplatesusedifferentenvironments_2() {
    check(
        "SyntaxBodyTest#officialRecursiveAndNonrecursiveTemplatesUseDifferentEnvironments/2",
        "(import (rnrs)) (letrec-syntax ((g (syntax-rules () ((_ x) (f x)))) (f (syntax-rules () ((_ x) x)))) (g 42))",
        "write",
        "42",
    );
}
#[test]
fn java_1201_syntaxbodytest_permissivecrossphaselocalmacroreferencesremainanexplicitprojectpolicy_1()
 {
    check(
        "SyntaxBodyTest#permissiveCrossPhaseLocalMacroReferencesRemainAnExplicitProjectPolicy/1",
        "(import (rnrs)) (define-syntax choose (syntax-rules () ((_ datum) #'11))) (list (let () (let-syntax ((choose (syntax-rules () ((_ datum) #'22))) (result (lambda (stx) (choose ignored)))) (define answer (result))) answer) (let () (letrec-syntax ((choose (syntax-rules () ((_ datum) #'22))) (result (lambda (stx) (choose ignored)))) (define answer (result))) answer))",
        "write",
        "(11 22)",
    );
}
#[test]
fn java_1202_syntaxbodytest_nestedlexicalsyntaxsubstitutionsstillallowruntimeshadowing_1() {
    check(
        "SyntaxBodyTest#nestedLexicalSyntaxSubstitutionsStillAllowRuntimeShadowing/1",
        "(import (rnrs)) (define-syntax m (syntax-rules () ((_) 'outer))) (let () (let-syntax ((m (syntax-rules () ((_) 10)))) (define a (let ((m +)) (m 1 2))) (let-syntax ((m (syntax-rules () ((_) 20)))) (define b (m))) (define c (m))) (list a b c (m)))",
        "write",
        "(3 20 10 outer)",
    );
}
#[test]
fn java_1203_syntaxbodytest_datumtosyntaxinheritslocalsyntaxbindingsfromanunrelatedtemplateidentifier_1()
 {
    check(
        "SyntaxBodyTest#datumToSyntaxInheritsLocalSyntaxBindingsFromAnUnrelatedTemplateIdentifier/1",
        "(import (rnrs)) (let () (let-syntax ((answer (syntax-rules () ((_) 42)))) (define-syntax use (lambda (stx) (datum->syntax #'anchor '(answer)))) (define x (use))) x)",
        "write",
        "42",
    );
}
#[test]
fn java_1204_syntaxbodytest_introducedkeywordscanbesplicedwithoutcapturingusernames_1() {
    check(
        "SyntaxBodyTest#introducedKeywordsCanBeSplicedWithoutCapturingUserNames/1",
        "(import (rnrs)) (define-syntax block (syntax-rules () ((_ name) (let-syntax ((private (syntax-rules () ((_) 42)))) (define name (private)))))) (let ((private 99)) (block result) (list result private))",
        "write",
        "(42 99)",
    );
}
#[test]
fn java_1205_syntaxbodytest_localsyntaxworksinexpressioncontextwithoutacceptingdefinitions_1() {
    check(
        "SyntaxBodyTest#localSyntaxWorksInExpressionContextWithoutAcceptingDefinitions/1",
        "(import (rnrs)) (list (if #t (let-syntax ((m (syntax-rules () ((_) (values 1 2))))) (call-with-values (lambda () (m)) +)) 0) (begin 0 (let-syntax ((m (syntax-rules () ((_) 4)))) (m))))",
        "write",
        "(3 4)",
    );
}
#[test]
fn java_1206_syntaxbodytest_localsyntaxworksinexpressioncontextwithoutacceptingdefinitions_2() {
    check(
        "SyntaxBodyTest#localSyntaxWorksInExpressionContextWithoutAcceptingDefinitions/2",
        "(import (rnrs)) (if #t (let-syntax () (define x 1) x) 0)",
        "error_any",
        "",
    );
}
#[test]
fn java_1207_syntaxbodytest_localsyntaxworksinexpressioncontextwithoutacceptingdefinitions_3() {
    check(
        "SyntaxBodyTest#localSyntaxWorksInExpressionContextWithoutAcceptingDefinitions/3",
        "(import (rnrs)) (if #t (let-syntax () (define x 1) x) 0)",
        "error",
        "compile",
    );
}
#[test]
fn java_1208_syntaxbodytest_emptydefinitionsplicesandemptyexpressionshavedistinctrules_1() {
    check(
        "SyntaxBodyTest#emptyDefinitionSplicesAndEmptyExpressionsHaveDistinctRules/1",
        "(import (rnrs)) (let () (begin) (letrec-syntax ()) 7)",
        "write",
        "7",
    );
}
#[test]
fn java_1209_syntaxbodytest_emptydefinitionsplicesandemptyexpressionshavedistinctrules_2() {
    check(
        "SyntaxBodyTest#emptyDefinitionSplicesAndEmptyExpressionsHaveDistinctRules/2 [输入 1]",
        "(import (rnrs)) (if #t (begin) 0)",
        "error",
        "compile",
    );
    check(
        "SyntaxBodyTest#emptyDefinitionSplicesAndEmptyExpressionsHaveDistinctRules/2 [输入 2]",
        "(import (rnrs)) (if #t (let-syntax ()) 0)",
        "error",
        "compile",
    );
    check(
        "SyntaxBodyTest#emptyDefinitionSplicesAndEmptyExpressionsHaveDistinctRules/2 [输入 3]",
        "(import (rnrs)) (let () 1 (begin))",
        "error",
        "compile",
    );
    check(
        "SyntaxBodyTest#emptyDefinitionSplicesAndEmptyExpressionsHaveDistinctRules/2 [输入 4]",
        "(import (rnrs)) (let () 1 (let-syntax ()))",
        "error",
        "compile",
    );
}
#[test]
fn java_1210_syntaxbodytest_emptydefinitionsplicesandemptyexpressionshavedistinctrules_3() {
    check(
        "SyntaxBodyTest#emptyDefinitionSplicesAndEmptyExpressionsHaveDistinctRules/3 [输入 1]",
        "(import (rnrs)) (if #t (begin) 0)",
        "error_any",
        "",
    );
    check(
        "SyntaxBodyTest#emptyDefinitionSplicesAndEmptyExpressionsHaveDistinctRules/3 [输入 2]",
        "(import (rnrs)) (if #t (let-syntax ()) 0)",
        "error_any",
        "",
    );
    check(
        "SyntaxBodyTest#emptyDefinitionSplicesAndEmptyExpressionsHaveDistinctRules/3 [输入 3]",
        "(import (rnrs)) (let () 1 (begin))",
        "error_any",
        "",
    );
    check(
        "SyntaxBodyTest#emptyDefinitionSplicesAndEmptyExpressionsHaveDistinctRules/3 [输入 4]",
        "(import (rnrs)) (let () 1 (let-syntax ()))",
        "error_any",
        "",
    );
}
#[test]
fn java_1211_syntaxbodytest_emptydefinitionsplicesandemptyexpressionshavedistinctrules_4() {
    check(
        "SyntaxBodyTest#emptyDefinitionSplicesAndEmptyExpressionsHaveDistinctRules/4 [输入 1]",
        "(import (rnrs)) (when #t)",
        "error",
        "compile",
    );
    check(
        "SyntaxBodyTest#emptyDefinitionSplicesAndEmptyExpressionsHaveDistinctRules/4 [输入 2]",
        "(import (rnrs)) (unless #f)",
        "error",
        "compile",
    );
}
#[test]
fn java_1212_syntaxbodytest_emptydefinitionsplicesandemptyexpressionshavedistinctrules_5() {
    check(
        "SyntaxBodyTest#emptyDefinitionSplicesAndEmptyExpressionsHaveDistinctRules/5 [输入 1]",
        "(import (rnrs)) (when #t)",
        "error_any",
        "",
    );
    check(
        "SyntaxBodyTest#emptyDefinitionSplicesAndEmptyExpressionsHaveDistinctRules/5 [输入 2]",
        "(import (rnrs)) (unless #f)",
        "error_any",
        "",
    );
}
#[test]
fn java_1213_syntaxbodytest_emptydefinitionsplicesandemptyexpressionshavedistinctrules_6() {
    check(
        "SyntaxBodyTest#emptyDefinitionSplicesAndEmptyExpressionsHaveDistinctRules/6",
        "(import (rnrs)) (do ((n 0 (+ n 1))) ((= n 1)))",
        "write",
        "#<unspecified>",
    );
}
#[test]
fn java_1214_syntaxbodytest_toplevelandlibrarysplicessupportexportedvaluesandtransformers_1() {
    check(
        "SyntaxBodyTest#topLevelAndLibrarySplicesSupportExportedValuesAndTransformers/1",
        "(library (local syntax) (export answer get) (import (rnrs)) (let-syntax ((private (syntax-rules () ((_) 42)))) (define answer (private)) (define-syntax get (syntax-rules () ((_) (private))))))\n(import (rnrs) (local syntax)) (list answer (get))",
        "write",
        "(42 42)",
    );
}
#[test]
fn java_1215_syntaxbodytest_toplevelandlibrarysplicessupportexportedvaluesandtransformers_2() {
    check(
        "SyntaxBodyTest#topLevelAndLibrarySplicesSupportExportedValuesAndTransformers/2",
        "(import (rnrs)) (let-syntax ((def (syntax-rules () ((_ name) (define name 42))))) (def answer)) answer",
        "write",
        "42",
    );
}
#[test]
fn java_1216_syntaxbodytest_localdefinitiongeneratorscanexportportablemacrobodies_1() {
    check(
        "SyntaxBodyTest#localDefinitionGeneratorsCanExportPortableMacroBodies/1",
        "(library (generated syntax) (export answer get) (import (rnrs)) (let-syntax ((def (syntax-rules () ((_ name value) (define name value)))) (defmacro (syntax-rules () ((_ name value) (define-syntax name (syntax-rules () ((_) value))))))) (def answer 42) (defmacro get 43)))\n(import (rnrs) (generated syntax)) (list answer (get))",
        "write",
        "(42 43)",
    );
}
#[test]
fn java_1217_syntaxbodytest_contextualidentifiersretainnestedruntimebindingsandmacrointroductionmarks_1()
 {
    check(
        "SyntaxBodyTest#contextualIdentifiersRetainNestedRuntimeBindingsAndMacroIntroductionMarks/1",
        "(import (rnrs)) (let-syntax ((answer (syntax-rules () ((_) 1)))) (let ((answer 42)) (define-syntax get (lambda (stx) (datum->syntax #'anchor 'answer))) (get)))",
        "write",
        "42",
    );
}
#[test]
fn java_1218_syntaxbodytest_contextualidentifiersretainnestedruntimebindingsandmacrointroductionmarks_2()
 {
    check(
        "SyntaxBodyTest#contextualIdentifiersRetainNestedRuntimeBindingsAndMacroIntroductionMarks/2",
        "(import (rnrs)) (define-syntax block (syntax-rules () ((_ output) (begin (let-syntax ((answer (syntax-rules () ((_) 42)))) (define-syntax get (lambda (input) (datum->syntax #'anchor '(answer))))) (define output (get)))))) (let () (block result) result)",
        "write",
        "42",
    );
}
#[test]
fn java_1219_syntaxbodytest_splicesrejectduplicatebindingsanddefinitionsafterexpressions_1() {
    check(
        "SyntaxBodyTest#splicesRejectDuplicateBindingsAndDefinitionsAfterExpressions/1 [输入 1]",
        "(import (rnrs)) (let-syntax ((m (syntax-rules () ((_) 1))) (m (syntax-rules () ((_) 2)))) (m))",
        "error",
        "compile",
    );
    check(
        "SyntaxBodyTest#splicesRejectDuplicateBindingsAndDefinitionsAfterExpressions/1 [输入 2]",
        "(import (rnrs)) (let () (let-syntax () (define x 1)) (define x 2) x)",
        "error",
        "compile",
    );
    check(
        "SyntaxBodyTest#splicesRejectDuplicateBindingsAndDefinitionsAfterExpressions/1 [输入 3]",
        "(import (rnrs)) (let () 0 (let-syntax () (define x 1)) x)",
        "error",
        "compile",
    );
    check(
        "SyntaxBodyTest#splicesRejectDuplicateBindingsAndDefinitionsAfterExpressions/1 [输入 4]",
        "(import (rnrs)) (let () (let-syntax ((m (syntax-rules () ((_) 1)))) (define m 2)) m)",
        "error",
        "compile",
    );
}
#[test]
fn java_1220_syntaxbodytest_splicesrejectduplicatebindingsanddefinitionsafterexpressions_2() {
    check(
        "SyntaxBodyTest#splicesRejectDuplicateBindingsAndDefinitionsAfterExpressions/2 [输入 1]",
        "(import (rnrs)) (let-syntax ((m (syntax-rules () ((_) 1))) (m (syntax-rules () ((_) 2)))) (m))",
        "error_any",
        "",
    );
    check(
        "SyntaxBodyTest#splicesRejectDuplicateBindingsAndDefinitionsAfterExpressions/2 [输入 2]",
        "(import (rnrs)) (let () (let-syntax () (define x 1)) (define x 2) x)",
        "error_any",
        "",
    );
    check(
        "SyntaxBodyTest#splicesRejectDuplicateBindingsAndDefinitionsAfterExpressions/2 [输入 3]",
        "(import (rnrs)) (let () 0 (let-syntax () (define x 1)) x)",
        "error_any",
        "",
    );
    check(
        "SyntaxBodyTest#splicesRejectDuplicateBindingsAndDefinitionsAfterExpressions/2 [输入 4]",
        "(import (rnrs)) (let () (let-syntax ((m (syntax-rules () ((_) 1)))) (define m 2)) m)",
        "error_any",
        "",
    );
}
#[test]
fn java_1221_syntaxcasetest_patternscapturewrappedvaluesandtemplatessubstitutethem_1() {
    check(
        "SyntaxCaseTest#patternsCaptureWrappedValuesAndTemplatesSubstituteThem/1",
        "(import (rnrs)) (syntax-case #'(a b) () ((x y) (syntax->datum #'(y x))))",
        "write",
        "(b a)",
    );
}
#[test]
fn java_1222_syntaxcasetest_patternscapturewrappedvaluesandtemplatessubstitutethem_2() {
    check(
        "SyntaxCaseTest#patternsCaptureWrappedValuesAndTemplatesSubstituteThem/2",
        "(import (rnrs)) (let ((x #'name)) (syntax-case x () (y (eq? #'y x))))",
        "write",
        "#t",
    );
}
#[test]
fn java_1223_syntaxcasetest_patternscapturewrappedvaluesandtemplatessubstitutethem_3() {
    check(
        "SyntaxCaseTest#patternsCaptureWrappedValuesAndTemplatesSubstituteThem/3",
        "(import (rnrs)) (syntax-case '(1 2) () ((a b) (list #'a #'b)))",
        "write",
        "(1 2)",
    );
}
#[test]
fn java_1224_syntaxcasetest_patternscapturewrappedvaluesandtemplatessubstitutethem_4() {
    check(
        "SyntaxCaseTest#patternsCaptureWrappedValuesAndTemplatesSubstituteThem/4",
        "(import (rnrs)) (syntax-case (cons #'a #'(b c)) () ((x . rest) (syntax-case #'rest () ((y . end) (list (pair? #'rest) (pair? #'end) (syntax->datum #'rest))))))",
        "write",
        "(#f #f (b c))",
    );
}
#[test]
fn java_1225_syntaxcasetest_literalscomparebindingsandsupportrenaming_1() {
    check(
        "SyntaxCaseTest#literalsCompareBindingsAndSupportRenaming/1",
        "(import (rnrs)) (list (syntax-case #'else (else) (else 'yes) (_ 'no)) (let ((outer #'else)) (let ((else 1)) (syntax-case outer (else) (else 'yes) (_ 'no)))))",
        "write",
        "(yes no)",
    );
}
#[test]
fn java_1226_syntaxcasetest_literalscomparebindingsandsupportrenaming_2() {
    check(
        "SyntaxCaseTest#literalsCompareBindingsAndSupportRenaming/2",
        "(import (rnrs) (rename (only (rnrs) car) (car first))) (syntax-case #'first (car) (car 'yes) (_ 'no))",
        "write",
        "yes",
    );
}
#[test]
fn java_1227_syntaxcasetest_patternshandleconstantsvectorsdottedtailsandwildcardrepetition_1() {
    check(
        "SyntaxCaseTest#patternsHandleConstantsVectorsDottedTailsAndWildcardRepetition/1",
        "(import (rnrs)) (list (syntax-case #'(a b . c) () ((x y . z) (syntax->datum #'z))) (syntax-case #'(a b c) () ((x . y) (syntax->datum #'y))) (syntax-case #'#(head 1 2 tail) (head tail) (#(head n ... tail) (syntax->datum #'(n ...)))) (syntax-case #'(1 \"x\" #t) () ((1 \"x\" #t) 'yes)))",
        "write",
        "(c (b c) (1 2) yes)",
    );
}
#[test]
fn java_1228_syntaxcasetest_patternshandleconstantsvectorsdottedtailsandwildcardrepetition_2() {
    check(
        "SyntaxCaseTest#patternsHandleConstantsVectorsDottedTailsAndWildcardRepetition/2",
        "(import (rnrs)) (syntax-case #'(1 2 3) () ((_ ...) 'yes))",
        "write",
        "yes",
    );
}
#[test]
fn java_1229_syntaxcasetest_nestedrepeatedcapturesretainemptydimensionsandflattening_1() {
    check(
        "SyntaxCaseTest#nestedRepeatedCapturesRetainEmptyDimensionsAndFlattening/1",
        "(import (rnrs)) (syntax-case #'((1 2) () (3)) () (((x ...) ...) (list (syntax->datum #'((x ...) ...)) (syntax->datum #'(x ... ...)))))",
        "write",
        "(((1 2) () (3)) (1 2 3))",
    );
}
#[test]
fn java_1230_syntaxcasetest_repeatedpatternscanhavesuffixesanddottedremainders_1() {
    check(
        "SyntaxCaseTest#repeatedPatternsCanHaveSuffixesAndDottedRemainders/1",
        "(import (rnrs)) (syntax-case #'(1 2 3 . tail) () ((a ... b . c) (list (syntax->datum #'(a ...)) (syntax->datum #'b) (syntax->datum #'c))))",
        "write",
        "((1 2) 3 tail)",
    );
}
#[test]
fn java_1231_syntaxcasetest_fenderstrythenextclausewithoutrepeatingtheinputexpression_1() {
    check(
        "SyntaxCaseTest#fendersTryTheNextClauseWithoutRepeatingTheInputExpression/1",
        "(import (rnrs)) (let ((inputs 0) (fenders 0)) (let ((result (syntax-case (begin (set! inputs (+ inputs 1)) #'x) () (x (begin (set! fenders (+ fenders 1)) #f) 'bad) (x (begin (set! fenders (+ fenders 1)) (identifier? #'x)) 'ok)))) (list result inputs fenders)))",
        "write",
        "(ok 1 2)",
    );
}
#[test]
fn java_1232_syntaxcasetest_templatesdistinguishwrappedconstantpartsandordinaryaggregateparts_1() {
    check(
        "SyntaxCaseTest#templatesDistinguishWrappedConstantPartsAndOrdinaryAggregateParts/1",
        "(import (rnrs)) (syntax-case #'name () (x (list (pair? #'(literal)) (pair? #'(x literal)) (identifier? (car #'(x literal))) (vector? #'#(literal)) (vector? #'#(x literal)))))",
        "write",
        "(#f #t #t #f #t)",
    );
}
#[test]
fn java_1233_syntaxcasetest_withsyntaxbindsparallelpatternsandallowsinternaldefinitions_1() {
    check(
        "SyntaxCaseTest#withSyntaxBindsParallelPatternsAndAllowsInternalDefinitions/1",
        "(import (rnrs)) (with-syntax (((x y) #'(a b)) (n 3)) (define result #'(y x n)) (syntax->datum result))",
        "write",
        "(b a 3)",
    );
}
#[test]
fn java_1234_syntaxcasetest_withsyntaxbindsparallelpatternsandallowsinternaldefinitions_2() {
    check(
        "SyntaxCaseTest#withSyntaxBindsParallelPatternsAndAllowsInternalDefinitions/2",
        "(import (rnrs)) (with-syntax ((x #'outer)) (list (with-syntax ((x #'inner)) (syntax->datum #'x)) (syntax->datum #'x)))",
        "write",
        "(inner outer)",
    );
}
#[test]
fn java_1235_syntaxcasetest_patternbindingsarelexicallyscopedandordinarybindingscanshadowthem_1() {
    check(
        "SyntaxCaseTest#patternBindingsAreLexicallyScopedAndOrdinaryBindingsCanShadowThem/1",
        "(import (rnrs)) (syntax-case #'name () (x (list (let ((x 2)) x) (syntax->datum #'x))))",
        "write",
        "(2 name)",
    );
}
#[test]
fn java_1236_syntaxcasetest_patternbindingsarelexicallyscopedandordinarybindingscanshadowthem_2() {
    check(
        "SyntaxCaseTest#patternBindingsAreLexicallyScopedAndOrdinaryBindingsCanShadowThem/2",
        "(import (rnrs)) (syntax-case #'name () (x x))",
        "error",
        "compile",
    );
}
#[test]
fn java_1237_syntaxcasetest_patternbindingsarelexicallyscopedandordinarybindingscanshadowthem_3() {
    check(
        "SyntaxCaseTest#patternBindingsAreLexicallyScopedAndOrdinaryBindingsCanShadowThem/3",
        "(import (rnrs)) (syntax-case #'name () (x (set! x 1)))",
        "error",
        "compile",
    );
}
#[test]
fn java_1238_syntaxcasetest_ellipsisescapescangenerateotherpatternmacros_1() {
    check(
        "SyntaxCaseTest#ellipsisEscapesCanGenerateOtherPatternMacros/1",
        "(import (rnrs)) (syntax->datum #'(... (syntax-rules () ((_ x ...) (list x ...)))))",
        "write",
        "(syntax-rules () ((_ x ...) (list x ...)))",
    );
}
#[test]
fn java_1239_syntaxcasetest_emptyandfailedmatchesraisesyntaxconditionscontainingtheoriginalinput_1()
{
    check(
        "SyntaxCaseTest#emptyAndFailedMatchesRaiseSyntaxConditionsContainingTheOriginalInput/1",
        "(import (rnrs)) (let ((form #'(a b))) (guard (c ((syntax-violation? c) (list (eq? form (syntax-violation-form c)) (syntax-violation-subform c)))) (syntax-case form () ((x) #'x))))",
        "write",
        "(#t #f)",
    );
}
#[test]
fn java_1240_syntaxcasetest_emptyandfailedmatchesraisesyntaxconditionscontainingtheoriginalinput_2()
{
    check(
        "SyntaxCaseTest#emptyAndFailedMatchesRaiseSyntaxConditionsContainingTheOriginalInput/2",
        "(import (rnrs)) (syntax-case #'x ())",
        "error",
        "syntax",
    );
}
#[test]
fn java_1241_syntaxcasetest_malformedpatternsandtemplatesfailbeforeruntime_1() {
    check(
        "SyntaxCaseTest#malformedPatternsAndTemplatesFailBeforeRuntime/1 [输入 1]",
        "(import (rnrs)) (syntax-case #'x (1) (_ 1))",
        "error",
        "syntax",
    );
    check(
        "SyntaxCaseTest#malformedPatternsAndTemplatesFailBeforeRuntime/1 [输入 2]",
        "(import (rnrs)) (syntax-case #'x (_) (_ 1))",
        "error",
        "syntax",
    );
    check(
        "SyntaxCaseTest#malformedPatternsAndTemplatesFailBeforeRuntime/1 [输入 3]",
        "(import (rnrs)) (syntax-case #'x (...) (_ 1))",
        "error",
        "syntax",
    );
    check(
        "SyntaxCaseTest#malformedPatternsAndTemplatesFailBeforeRuntime/1 [输入 4]",
        "(import (rnrs)) (syntax-case #'(1 2) () ((x x) 1))",
        "error",
        "syntax",
    );
    check(
        "SyntaxCaseTest#malformedPatternsAndTemplatesFailBeforeRuntime/1 [输入 5]",
        "(import (rnrs)) (syntax-case #'(1) () ((x ...) #'x))",
        "error",
        "syntax",
    );
    check(
        "SyntaxCaseTest#malformedPatternsAndTemplatesFailBeforeRuntime/1 [输入 6]",
        "(import (rnrs)) (syntax-case #'(1) () ((x ...) #'(x ... ...)))",
        "error",
        "syntax",
    );
    check(
        "SyntaxCaseTest#malformedPatternsAndTemplatesFailBeforeRuntime/1 [输入 7]",
        "(import (rnrs)) #'(x ...)",
        "error",
        "syntax",
    );
    check(
        "SyntaxCaseTest#malformedPatternsAndTemplatesFailBeforeRuntime/1 [输入 8]",
        "(import (rnrs)) #'(... x y)",
        "error",
        "syntax",
    );
    check(
        "SyntaxCaseTest#malformedPatternsAndTemplatesFailBeforeRuntime/1 [输入 9]",
        "(import (rnrs)) (with-syntax ((x #'a) (x #'b)) #'x)",
        "error",
        "syntax",
    );
}
#[test]
fn java_1242_syntaxcasetest_malformedpatternsandtemplatesfailbeforeruntime_2() {
    check(
        "SyntaxCaseTest#malformedPatternsAndTemplatesFailBeforeRuntime/2",
        "(import (rnrs)) (with-syntax (((x ...) #'(1 2)) ((y ...) #'(3))) #'((x y) ...))",
        "error",
        "syntax",
    );
}
#[test]
fn java_1243_syntaxcasetest_multiplevaluesandtailpositionusetheexistingvmcontrolmodel_2() {
    check(
        "SyntaxCaseTest#multipleValuesAndTailPositionUseTheExistingVmControlModel/2",
        "(import (rnrs)) (define (loop n) (syntax-case n () (x (if (= n 0) n (loop (- n 1)))))) (loop 10000)",
        "write",
        "0",
    );
}
#[test]
fn java_1244_syntaxobjecttest_identifiersarewrappedsymbolsandnotrawsymbolsorotherwrappedobjects_1()
{
    check(
        "SyntaxObjectTest#identifiersAreWrappedSymbolsAndNotRawSymbolsOrOtherWrappedObjects/1",
        "(import (rnrs) (rnrs mutable-pairs)) (list (identifier? #'x) (identifier? 'x) (identifier? #'(x)) (identifier? #'1) (identifier? 1))",
        "write",
        "(#t #f #f #f #f)",
    );
}
#[test]
fn java_1245_syntaxobjecttest_identifiersarewrappedsymbolsandnotrawsymbolsorotherwrappedobjects_2()
{
    check(
        "SyntaxObjectTest#identifiersAreWrappedSymbolsAndNotRawSymbolsOrOtherWrappedObjects/2",
        "(import (rnrs) (rnrs mutable-pairs)) #'x",
        "write",
        "#<syntax>",
    );
}
#[test]
fn java_1246_syntaxobjecttest_syntaxconversionstraverselistsvectorsdottedtailsandunicode_1() {
    check(
        "SyntaxObjectTest#syntaxConversionsTraverseListsVectorsDottedTailsAndUnicode/1",
        "(import (rnrs) (rnrs mutable-pairs)) (list (syntax->datum #'(a #(b \"中文\") . c)) (syntax->datum (cons #'x (cons #'y #'z))) (syntax->datum (vector #'x (list #'y))))",
        "write",
        "((a #(b \"中文\") . c) (x y . z) #(x (y)))",
    );
}
#[test]
fn java_1247_syntaxobjecttest_syntaxconversionstraverselistsvectorsdottedtailsandunicode_2() {
    check(
        "SyntaxObjectTest#syntaxConversionsTraverseListsVectorsDottedTailsAndUnicode/2",
        "(import (rnrs) (rnrs mutable-pairs)) (syntax->datum (datum->syntax #'here '(a #((b . c)))))",
        "write",
        "(a #((b . c)))",
    );
}
#[test]
fn java_1248_syntaxobjecttest_freeidentityfollowslexicalbindingswhileboundidentityfollowsmarks_1() {
    check(
        "SyntaxObjectTest#freeIdentityFollowsLexicalBindingsWhileBoundIdentityFollowsMarks/1",
        "(import (rnrs) (rnrs mutable-pairs)) (let ((x 1)) (let ((outer #'x)) (let ((x 2)) (list (free-identifier=? outer #'x) (bound-identifier=? outer #'x) (free-identifier=? #'x #'x) (free-identifier=? #'unbound #'unbound) (free-identifier=? #'unbound #'other)))))",
        "write",
        "(#f #t #t #t #f)",
    );
}
#[test]
fn java_1249_syntaxobjecttest_freeidentityfollowslexicalbindingswhileboundidentityfollowsmarks_2() {
    check(
        "SyntaxObjectTest#freeIdentityFollowsLexicalBindingsWhileBoundIdentityFollowsMarks/2",
        "(import (rnrs) (rename (only (rnrs) car) (car first))) (list (free-identifier=? #'car #'first) (bound-identifier=? #'car #'first))",
        "write",
        "(#t #f)",
    );
}
#[test]
fn java_1250_syntaxobjecttest_datumtosyntaxusesthetemplatecontextandpreservesembeddedcontexts_1() {
    check(
        "SyntaxObjectTest#datumToSyntaxUsesTheTemplateContextAndPreservesEmbeddedContexts/1",
        "(import (rnrs) (rnrs mutable-pairs)) (let ((x 1)) (let ((outer #'x)) (let ((x 2)) (list (free-identifier=? outer (datum->syntax outer 'x)) (free-identifier=? #'x (datum->syntax outer 'x))))))",
        "write",
        "(#t #f)",
    );
}
#[test]
fn java_1251_syntaxobjecttest_temporariesareidentifierswithdistinctbindingsandacceptbothlistrepresentations_1()
 {
    check(
        "SyntaxObjectTest#temporariesAreIdentifiersWithDistinctBindingsAndAcceptBothListRepresentations/1",
        "(import (rnrs) (rnrs mutable-pairs)) (let* ((ids (generate-temporaries #'(a a))) (x (car ids)) (y (cadr ids))) (list (identifier? x) (identifier? y) (bound-identifier=? x y) (free-identifier=? x y) (length (generate-temporaries '())) (length (generate-temporaries (list #'a #'b)))))",
        "write",
        "(#t #t #f #f 0 2)",
    );
}
#[test]
fn java_1252_syntaxobjecttest_syntaxviolationpreservesoriginalobjectsandinferredwho_1() {
    check(
        "SyntaxObjectTest#syntaxViolationPreservesOriginalObjectsAndInferredWho/1",
        "(import (rnrs) (rnrs mutable-pairs)) (let ((form #'(sample x)) (sub #'x)) (guard (c ((syntax-violation? c) (list (syntax-violation? c) (condition-who c) (condition-message c) (eq? form (syntax-violation-form c)) (eq? sub (syntax-violation-subform c))))) (syntax-violation #f \"bad\" form sub)))",
        "write",
        "(#t sample \"bad\" #t #t)",
    );
}
#[test]
fn java_1253_syntaxobjecttest_syntaxviolationpreservesoriginalobjectsandinferredwho_2() {
    check(
        "SyntaxObjectTest#syntaxViolationPreservesOriginalObjectsAndInferredWho/2",
        "(import (rnrs) (rnrs mutable-pairs)) (list (guard (c (else (condition-who c))) (syntax-violation #f \"x\" #'sample)) (guard (c (else (who-condition? c))) (syntax-violation #f \"x\" '(sample))) (guard (c (else (syntax-violation-subform c))) (syntax-violation 'sample \"x\" #'sample)))",
        "write",
        "(sample #f #f)",
    );
}
#[test]
fn java_1254_syntaxobjecttest_introducedidentifiersshareanexpansionmarkanddifferacrossexpansions_1()
{
    check(
        "SyntaxObjectTest#introducedIdentifiersShareAnExpansionMarkAndDifferAcrossExpansions/1",
        "(import (rnrs) (rnrs mutable-pairs)) (define-syntax ids (syntax-rules () ((_ ) (list #'x #'x)))) (let ((a (ids)) (b (ids))) (list (bound-identifier=? (car a) (cadr a)) (bound-identifier=? (car a) (car b))))",
        "write",
        "(#t #f)",
    );
}
#[test]
fn java_1255_syntaxobjecttest_invalidtypesaritiesandcyclicstructuresfailwithintheboundary_1() {
    check(
        "SyntaxObjectTest#invalidTypesAritiesAndCyclicStructuresFailWithinTheBoundary/1 [输入 1]",
        "(import (rnrs) (rnrs mutable-pairs)) (datum->syntax #f 'x)",
        "error",
        "assertion",
    );
    check(
        "SyntaxObjectTest#invalidTypesAritiesAndCyclicStructuresFailWithinTheBoundary/1 [输入 2]",
        "(import (rnrs) (rnrs mutable-pairs)) (bound-identifier=? #'x 'x)",
        "error",
        "assertion",
    );
    check(
        "SyntaxObjectTest#invalidTypesAritiesAndCyclicStructuresFailWithinTheBoundary/1 [输入 3]",
        "(import (rnrs) (rnrs mutable-pairs)) (free-identifier=? 1 #'x)",
        "error",
        "assertion",
    );
    check(
        "SyntaxObjectTest#invalidTypesAritiesAndCyclicStructuresFailWithinTheBoundary/1 [输入 4]",
        "(import (rnrs) (rnrs mutable-pairs)) (generate-temporaries '(x . y))",
        "error",
        "assertion",
    );
    check(
        "SyntaxObjectTest#invalidTypesAritiesAndCyclicStructuresFailWithinTheBoundary/1 [输入 5]",
        "(import (rnrs) (rnrs mutable-pairs)) (generate-temporaries #'(x . y))",
        "error",
        "assertion",
    );
    check(
        "SyntaxObjectTest#invalidTypesAritiesAndCyclicStructuresFailWithinTheBoundary/1 [输入 6]",
        "(import (rnrs) (rnrs mutable-pairs)) (syntax-violation 1 \"x\" #'x)",
        "error",
        "assertion",
    );
    check(
        "SyntaxObjectTest#invalidTypesAritiesAndCyclicStructuresFailWithinTheBoundary/1 [输入 7]",
        "(import (rnrs) (rnrs mutable-pairs)) (syntax-violation #f 1 #'x)",
        "error",
        "assertion",
    );
}
#[test]
fn java_1256_syntaxobjecttest_invalidtypesaritiesandcyclicstructuresfailwithintheboundary_2() {
    check(
        "SyntaxObjectTest#invalidTypesAritiesAndCyclicStructuresFailWithinTheBoundary/2",
        "(import (rnrs) (rnrs mutable-pairs)) (identifier?)",
        "error",
        "arity",
    );
}
#[test]
fn java_1257_syntaxobjecttest_invalidtypesaritiesandcyclicstructuresfailwithintheboundary_3() {
    check(
        "SyntaxObjectTest#invalidTypesAritiesAndCyclicStructuresFailWithinTheBoundary/3",
        "(import (rnrs) (rnrs mutable-pairs)) (make-variable-transformer 1)",
        "error",
        "type",
    );
}
#[test]
fn java_1258_syntaxobjecttest_invalidtypesaritiesandcyclicstructuresfailwithintheboundary_4() {
    check(
        "SyntaxObjectTest#invalidTypesAritiesAndCyclicStructuresFailWithinTheBoundary/4",
        "(import (rnrs) (rnrs mutable-pairs)) (let ((p (list #'x))) (set-cdr! p p) (syntax->datum p))",
        "error",
        "assertion",
    );
}
#[test]
fn java_1259_syntaxobjecttest_invalidtypesaritiesandcyclicstructuresfailwithintheboundary_5() {
    check(
        "SyntaxObjectTest#invalidTypesAritiesAndCyclicStructuresFailWithinTheBoundary/5",
        "(import (rnrs) (rnrs mutable-pairs)) (let ((p (list #'x))) (set-cdr! p p) (generate-temporaries p))",
        "error",
        "assertion",
    );
}
#[test]
fn java_1260_syntaxobjecttest_invalidtypesaritiesandcyclicstructuresfailwithintheboundary_6() {
    check(
        "SyntaxObjectTest#invalidTypesAritiesAndCyclicStructuresFailWithinTheBoundary/6",
        "(import (rnrs) (rnrs mutable-pairs)) (let ((p (list 'x))) (set-cdr! p p) (datum->syntax #'x p))",
        "error",
        "assertion",
    );
}
#[test]
fn java_1261_syntaxobjecttest_invalidtypesaritiesandcyclicstructuresfailwithintheboundary_7() {
    check(
        "SyntaxObjectTest#invalidTypesAritiesAndCyclicStructuresFailWithinTheBoundary/7",
        "(import (rnrs) (rnrs mutable-pairs)) (let ((v (vector #f))) (vector-set! v 0 v) (syntax->datum v))",
        "error",
        "assertion",
    );
}
#[test]
fn java_1262_syntaxobjecttest_variabletransformerconstructorhasanopaqueruntimerepresentation_1() {
    check(
        "SyntaxObjectTest#variableTransformerConstructorHasAnOpaqueRuntimeRepresentation/1",
        "(import (rnrs) (rnrs mutable-pairs)) (let ((t (make-variable-transformer (lambda (x) x)))) (list (procedure? t) t))",
        "write",
        "(#f #<variable-transformer>)",
    );
}
#[test]
fn java_1263_syntaxrulestest_introducedbindingscannotcaptureusesitevariables_1() {
    check(
        "SyntaxRulesTest#introducedBindingsCannotCaptureUseSiteVariables/1",
        "(define-syntax swap! (syntax-rules () ((_ a b) (let ((temp a)) (set! a b) (set! b temp))))) (let ((x 1) (y 2) (temp 99)) (swap! x y) (list x y temp))",
        "write",
        "(2 1 99)",
    );
}
#[test]
fn java_1264_syntaxrulestest_introducedfreereferencesusetheirdefiningbindings_1() {
    check(
        "SyntaxRulesTest#introducedFreeReferencesUseTheirDefiningBindings/1",
        "(define-syntax pair (syntax-rules () ((_ x y) (cons x (cons y '()))))) (let ((cons #f)) (pair 1 2))",
        "write",
        "(1 2)",
    );
}
#[test]
fn java_1265_syntaxrulestest_introducedfreereferencesusetheirdefiningbindings_2() {
    check(
        "SyntaxRulesTest#introducedFreeReferencesUseTheirDefiningBindings/2",
        "(let ((x 10)) (let-syntax ((read-x (syntax-rules () ((_) x)))) (let ((x 20)) (read-x))))",
        "write",
        "10",
    );
}
#[test]
fn java_1266_syntaxrulestest_introducedfreereferencesusetheirdefiningbindings_3() {
    check(
        "SyntaxRulesTest#introducedFreeReferencesUseTheirDefiningBindings/3",
        "(let-syntax ((choose (syntax-rules () ((_ test a b) (if test a b))))) (let ((if +)) (choose #t 3 unbound)))",
        "write",
        "3",
    );
}
#[test]
fn java_1267_syntaxrulestest_literalidentifierscomparebindings_1() {
    check(
        "SyntaxRulesTest#literalIdentifiersCompareBindings/1",
        "(define-syntax classify (syntax-rules (else) ((_ else) 'literal) ((_ x) 'variable))) (list (classify else) (let ((else 4)) (classify else)))",
        "write",
        "(literal variable)",
    );
}
#[test]
fn java_1268_syntaxrulestest_literalidentifierscomparebindings_2() {
    check(
        "SyntaxRulesTest#literalIdentifiersCompareBindings/2",
        "(let ((tag 1)) (let-syntax ((m (syntax-rules (tag) ((_ tag) 'same) ((_ x) 'different)))) (let ((tag 2)) (m tag))))",
        "write",
        "different",
    );
}
#[test]
fn java_1269_syntaxrulestest_nestedandemptyrepetitionspreservedimensions_1() {
    check(
        "SyntaxRulesTest#nestedAndEmptyRepetitionsPreserveDimensions/1",
        "(define-syntax rows (syntax-rules () ((_ ((x ...) ...)) (list (list x ...) ...)))) (rows ((1 2) () (3)))",
        "write",
        "((1 2) () (3))",
    );
}
#[test]
fn java_1270_syntaxrulestest_nestedandemptyrepetitionspreservedimensions_2() {
    check(
        "SyntaxRulesTest#nestedAndEmptyRepetitionsPreserveDimensions/2",
        "(define-syntax rows (syntax-rules () ((_ ((x ...) ...)) (list (list x ...) ...)))) (rows ())",
        "write",
        "()",
    );
}
#[test]
fn java_1271_syntaxrulestest_nestedandemptyrepetitionspreservedimensions_3() {
    check(
        "SyntaxRulesTest#nestedAndEmptyRepetitionsPreserveDimensions/3",
        "(define-syntax collect (syntax-rules () ((_ x ... last) (list x ... last)))) (collect 1 2 3)",
        "write",
        "(1 2 3)",
    );
}
#[test]
fn java_1272_syntaxrulestest_nestedandemptyrepetitionspreservedimensions_4() {
    check(
        "SyntaxRulesTest#nestedAndEmptyRepetitionsPreserveDimensions/4",
        "(define-syntax bad (syntax-rules () ((_ (x ...) (y ...)) (list (cons x y) ...)))) (bad (1 2) (3))",
        "error",
        "syntax",
    );
}
#[test]
fn java_1273_syntaxrulestest_nestedandemptyrepetitionspreservedimensions_5() {
    check(
        "SyntaxRulesTest#nestedAndEmptyRepetitionsPreserveDimensions/5",
        "(define-syntax bad (syntax-rules () ((_ x ...) x))) (bad 1 2)",
        "error",
        "syntax",
    );
}
#[test]
fn java_1274_syntaxrulestest_vectordottedpatternsandquotedtemplateswork_1() {
    check(
        "SyntaxRulesTest#vectorDottedPatternsAndQuotedTemplatesWork/1",
        "(define-syntax split (syntax-rules () ((_ (x . rest)) (list x 'rest)))) (split (1 2 3))",
        "write",
        "(1 (2 3))",
    );
}
#[test]
fn java_1275_syntaxrulestest_vectordottedpatternsandquotedtemplateswork_2() {
    check(
        "SyntaxRulesTest#vectorDottedPatternsAndQuotedTemplatesWork/2",
        "(define-syntax v (syntax-rules () ((_ #(x ...)) (list x ...)))) (v #(1 2))",
        "write",
        "(1 2)",
    );
}
#[test]
fn java_1276_syntaxrulestest_vectordottedpatternsandquotedtemplateswork_3() {
    check(
        "SyntaxRulesTest#vectorDottedPatternsAndQuotedTemplatesWork/3",
        "(define-syntax q (syntax-rules () ((_ x) '(hello x)))) (q world)",
        "write",
        "(hello world)",
    );
}
#[test]
fn java_1277_syntaxrulestest_consecutiveellipsesflattenraggeddimensions_1() {
    check(
        "SyntaxRulesTest#consecutiveEllipsesFlattenRaggedDimensions/1",
        "(define-syntax flatten (syntax-rules () ((_ ((x ...) ...)) (list x ... ...)))) (flatten ((1 2) () (3) (4 5)))",
        "write",
        "(1 2 3 4 5)",
    );
}
#[test]
fn java_1278_syntaxrulestest_consecutiveellipsesflattenraggeddimensions_2() {
    check(
        "SyntaxRulesTest#consecutiveEllipsesFlattenRaggedDimensions/2",
        "(define-syntax flatten (syntax-rules () ((_ ((x ...) ...)) (list x ... ...)))) (flatten ())",
        "write",
        "()",
    );
}
#[test]
fn java_1279_syntaxrulestest_consecutiveellipsesflattenraggeddimensions_3() {
    check(
        "SyntaxRulesTest#consecutiveEllipsesFlattenRaggedDimensions/3",
        "(define-syntax flatten (syntax-rules () ((_ ((y x ...) ...)) (list (list x 'y) ... ...)))) (flatten ((a 1 2) (b 3)))",
        "write",
        "((1 a) (2 a) (3 b))",
    );
}
#[test]
fn java_1280_syntaxrulestest_consecutiveellipsesflattenraggeddimensions_4() {
    check(
        "SyntaxRulesTest#consecutiveEllipsesFlattenRaggedDimensions/4",
        "(define-syntax bad (syntax-rules () ((_ x ...) (list x ... ...)))) (bad 1 2)",
        "error",
        "syntax",
    );
}
#[test]
fn java_1281_syntaxrulestest_escapedellipsesgenerateothertransformers_1() {
    check(
        "SyntaxRulesTest#escapedEllipsesGenerateOtherTransformers/1",
        "(define-syntax define-list (syntax-rules () ((_ name) (define-syntax name (syntax-rules () ((_ x (... ...)) (list x (... ...)))))))) (define-list gather) (gather 1 2 3)",
        "write",
        "(1 2 3)",
    );
}
#[test]
fn java_1282_syntaxrulestest_escapedellipsesgenerateothertransformers_2() {
    check(
        "SyntaxRulesTest#escapedEllipsesGenerateOtherTransformers/2",
        "(define-syntax escaped (syntax-rules () ((_) (... '(a ... (... x)))))) (escaped)",
        "write",
        "(a ... (... x))",
    );
}
#[test]
fn java_1283_syntaxrulestest_escapedellipsesgenerateothertransformers_3() {
    check(
        "SyntaxRulesTest#escapedEllipsesGenerateOtherTransformers/3",
        "(define-syntax escaped (syntax-rules () ((_ x) (... 'x)))) (escaped (1 2))",
        "write",
        "(1 2)",
    );
}
#[test]
fn java_1284_syntaxrulestest_escapedellipsesgenerateothertransformers_4() {
    check(
        "SyntaxRulesTest#escapedEllipsesGenerateOtherTransformers/4",
        "(define-syntax bad (syntax-rules () ((_) (... x y)))) (bad)",
        "error",
        "syntax",
    );
}
#[test]
fn java_1285_syntaxrulestest_localandrecursivetransformersrespectsyntaxscope_1() {
    check(
        "SyntaxRulesTest#localAndRecursiveTransformersRespectSyntaxScope/1",
        "(letrec-syntax ((collect (syntax-rules () ((_ () acc) acc) ((_ (x rest ...) acc) (collect (rest ...) (append acc (list x))))))) (collect (1 2 3) '()))",
        "write",
        "(1 2 3)",
    );
}
#[test]
fn java_1286_syntaxrulestest_localandrecursivetransformersrespectsyntaxscope_2() {
    check(
        "SyntaxRulesTest#localAndRecursiveTransformersRespectSyntaxScope/2",
        "((lambda () (define-syntax nine (syntax-rules () ((_) 9))) (nine)))",
        "write",
        "9",
    );
}
#[test]
fn java_1287_syntaxrulestest_localandrecursivetransformersrespectsyntaxscope_3() {
    check(
        "SyntaxRulesTest#localAndRecursiveTransformersRespectSyntaxScope/3",
        "(define-syntax def (syntax-rules () ((_ name value) (define name value)))) ((lambda () (def x 4) x))",
        "write",
        "4",
    );
}
#[test]
fn java_1288_syntaxrulestest_localandrecursivetransformersrespectsyntaxscope_4() {
    check(
        "SyntaxRulesTest#localAndRecursiveTransformersRespectSyntaxScope/4",
        "(let-syntax ((m (syntax-rules () ((_) 1)))) (m)) (m)",
        "error",
        "unbound",
    );
}
#[test]
fn java_1289_syntaxrulestest_malicioustransformersandmalformedrulesarebounded_1() {
    check(
        "SyntaxRulesTest#maliciousTransformersAndMalformedRulesAreBounded/1",
        "(define-syntax forever (syntax-rules () ((_ x) (forever x)))) (forever 1)",
        "error",
        "restriction",
    );
}
#[test]
fn java_1290_syntaxrulestest_malicioustransformersandmalformedrulesarebounded_2() {
    check(
        "SyntaxRulesTest#maliciousTransformersAndMalformedRulesAreBounded/2",
        "(define-syntax forever (syntax-rules () ((_) (if #t (forever) 1)))) (forever)",
        "error",
        "restriction",
    );
}
#[test]
fn java_1291_syntaxrulestest_malicioustransformersandmalformedrulesarebounded_3() {
    check(
        "SyntaxRulesTest#maliciousTransformersAndMalformedRulesAreBounded/3",
        "(define-syntax dup (syntax-rules () ((_ x x) x)))",
        "error",
        "syntax",
    );
}
#[test]
fn java_1292_syntaxrulestest_malicioustransformersandmalformedrulesarebounded_4() {
    check(
        "SyntaxRulesTest#maliciousTransformersAndMalformedRulesAreBounded/4",
        "(define-syntax one (syntax-rules () ((_ x) x))) (one)",
        "error",
        "syntax",
    );
}
#[test]
fn java_1293_syntaxrulestest_internaldefinitionsshadowouterliteralbindingsbeforeexpansion_1() {
    check(
        "SyntaxRulesTest#internalDefinitionsShadowOuterLiteralBindingsBeforeExpansion/1",
        "(let ((tag 1)) ((lambda () (define-syntax m (syntax-rules (tag) ((_ tag) 'same) ((_ x) 'different))) (define tag 2) (let ((tag 3)) (m tag)))))",
        "write",
        "different",
    );
}
#[test]
fn java_1294_syntaxrulestest_importedtransformerandauxiliarynamescanberenamed_1() {
    check(
        "SyntaxRulesTest#importedTransformerAndAuxiliaryNamesCanBeRenamed/1",
        "(import (rnrs base) (prefix (rnrs base) s:)) (s:define-syntax collect (s:syntax-rules () ((s:_ x s:...) (s:list x s:...)))) (collect 1 2 3)",
        "write",
        "(1 2 3)",
    );
}
#[test]
fn java_1295_syntaxrulestest_importedtransformerandauxiliarynamescanberenamed_2() {
    check(
        "SyntaxRulesTest#importedTransformerAndAuxiliaryNamesCanBeRenamed/2",
        "(import (except (rnrs base) _) (rename (only (rnrs base) _) (_ ignore))) (define-syntax pick (syntax-rules () ((name ignore x ...) (list x ...)))) (pick unused 1 2)",
        "write",
        "(1 2)",
    );
}
#[test]
fn java_1296_syntaxrulestest_importedtransformerandauxiliarynamescanberenamed_3() {
    check(
        "SyntaxRulesTest#importedTransformerAndAuxiliaryNamesCanBeRenamed/3",
        "(let ((_ 1)) (let-syntax ((m (syntax-rules () ((_ _) _)))) (m 4)))",
        "write",
        "4",
    );
}
#[test]
fn java_1297_toplevelprogramtest_forwardreferenceskeepthewholeprogramregionanduninitializedchecks_1()
 {
    check(
        "TopLevelProgramTest#forwardReferencesKeepTheWholeProgramRegionAndUninitializedChecks/1",
        "(import (rnrs)) (define (get) later) 0 (define later 42) (get)",
        "write",
        "42",
    );
}
#[test]
fn java_1298_toplevelprogramtest_forwardreferenceskeepthewholeprogramregionanduninitializedchecks_2()
 {
    check(
        "TopLevelProgramTest#forwardReferencesKeepTheWholeProgramRegionAndUninitializedChecks/2",
        "(import (rnrs)) later (define later 42) later",
        "error",
        "uninitialized",
    );
}
#[test]
fn java_1299_toplevelprogramtest_forwardreferenceskeepthewholeprogramregionanduninitializedchecks_3()
 {
    check(
        "TopLevelProgramTest#forwardReferencesKeepTheWholeProgramRegionAndUninitializedChecks/3",
        "(import (rnrs)) later (define later 42) later",
        "error_any",
        "",
    );
}
#[test]
fn java_1300_toplevelprogramtest_syntaxdefinitionsandmacrogenerateddefinitionscanfollowexpressions_1()
 {
    check(
        "TopLevelProgramTest#syntaxDefinitionsAndMacroGeneratedDefinitionsCanFollowExpressions/1",
        "(import (rnrs)) 0 (define-syntax def (syntax-rules () ((_ name value) (define name value)))) (def x 41) x (begin (def y 42) y) (let-syntax ((local (syntax-rules () ((_ name) (define name 43))))) (local z)) (list x y z)",
        "write",
        "(41 42 43)",
    );
}
#[test]
fn java_1301_toplevelprogramtest_recordsconditionsandenumerationscanfollowexpressions_1() {
    check(
        "TopLevelProgramTest#recordsConditionsAndEnumerationsCanFollowExpressions/1",
        "(import (rnrs)) 0 (define-record-type item (fields value)) (item-value (make-item 1)) (define-enumeration color (red blue) colors) 0 (define-condition-type &sample &condition make-sample sample? (value sample-value)) (list (item-value (make-item 42)) (color red) (sample-value (make-sample 43)))",
        "write",
        "(42 red 43)",
    );
}
#[test]
fn java_1302_toplevelprogramtest_nonfinalexpressionsdiscardanyvaluecountandfinalexpressionspreserveit_2()
 {
    check(
        "TopLevelProgramTest#nonfinalExpressionsDiscardAnyValueCountAndFinalExpressionsPreserveIt/2",
        "(import (rnrs)) 0 (begin) (let-syntax ()) (letrec-syntax ()) 42",
        "write",
        "42",
    );
}
#[test]
fn java_1303_toplevelprogramtest_toplevelflexibilitydoesnotpermitduplicateorimportedbindings_1() {
    check(
        "TopLevelProgramTest#topLevelFlexibilityDoesNotPermitDuplicateOrImportedBindings/1 [输入 1]",
        "(import (rnrs)) 0 (define x 1) x (define x 2)",
        "error",
        "compile",
    );
    check(
        "TopLevelProgramTest#topLevelFlexibilityDoesNotPermitDuplicateOrImportedBindings/1 [输入 2]",
        "(import (rnrs)) 0 (define + 1)",
        "error",
        "compile",
    );
    check(
        "TopLevelProgramTest#topLevelFlexibilityDoesNotPermitDuplicateOrImportedBindings/1 [输入 3]",
        "(import (rnrs)) 0 (define-syntax + (syntax-rules () ((_) 42)))",
        "error",
        "compile",
    );
    check(
        "TopLevelProgramTest#topLevelFlexibilityDoesNotPermitDuplicateOrImportedBindings/1 [输入 4]",
        "(import (rnrs)) 0 (define-syntax m (syntax-rules () ((_) 42))) 0 (define m 1)",
        "error",
        "compile",
    );
    check(
        "TopLevelProgramTest#topLevelFlexibilityDoesNotPermitDuplicateOrImportedBindings/1 [输入 5]",
        "(import (rnrs)) 0 (+ 1 (define x 2))",
        "error",
        "compile",
    );
}
#[test]
fn java_1304_toplevelprogramtest_toplevelflexibilitydoesnotpermitduplicateorimportedbindings_2() {
    check(
        "TopLevelProgramTest#topLevelFlexibilityDoesNotPermitDuplicateOrImportedBindings/2 [输入 1]",
        "(import (rnrs)) 0 (define x 1) x (define x 2)",
        "error_any",
        "",
    );
    check(
        "TopLevelProgramTest#topLevelFlexibilityDoesNotPermitDuplicateOrImportedBindings/2 [输入 2]",
        "(import (rnrs)) 0 (define + 1)",
        "error_any",
        "",
    );
    check(
        "TopLevelProgramTest#topLevelFlexibilityDoesNotPermitDuplicateOrImportedBindings/2 [输入 3]",
        "(import (rnrs)) 0 (define-syntax + (syntax-rules () ((_) 42)))",
        "error_any",
        "",
    );
    check(
        "TopLevelProgramTest#topLevelFlexibilityDoesNotPermitDuplicateOrImportedBindings/2 [输入 4]",
        "(import (rnrs)) 0 (define-syntax m (syntax-rules () ((_) 42))) 0 (define m 1)",
        "error_any",
        "",
    );
    check(
        "TopLevelProgramTest#topLevelFlexibilityDoesNotPermitDuplicateOrImportedBindings/2 [输入 5]",
        "(import (rnrs)) 0 (+ 1 (define x 2))",
        "error_any",
        "",
    );
}
#[test]
fn java_1305_toplevelprogramtest_libraryandinternalbodiesstillrequiredefinitionsbeforeexpressions_1()
 {
    check(
        "TopLevelProgramTest#libraryAndInternalBodiesStillRequireDefinitionsBeforeExpressions/1 [输入 1]",
        "(import (rnrs)) (let () 0 (define x 42) x)",
        "error",
        "compile",
    );
    check(
        "TopLevelProgramTest#libraryAndInternalBodiesStillRequireDefinitionsBeforeExpressions/1 [输入 2]",
        "(import (rnrs)) (let () 0 (begin (define x 42)) x)",
        "error",
        "compile",
    );
    check(
        "TopLevelProgramTest#libraryAndInternalBodiesStillRequireDefinitionsBeforeExpressions/1 [输入 3]",
        "(import (rnrs)) (let () 0 (define-syntax m (syntax-rules () ((_) 42))) (m))",
        "error",
        "compile",
    );
    check(
        "TopLevelProgramTest#libraryAndInternalBodiesStillRequireDefinitionsBeforeExpressions/1 [输入 4]",
        "(import (rnrs)) (let () 0 (define-record-type item (fields value)) 42)",
        "error",
        "compile",
    );
}
#[test]
fn java_1306_toplevelprogramtest_libraryandinternalbodiesstillrequiredefinitionsbeforeexpressions_2()
 {
    check(
        "TopLevelProgramTest#libraryAndInternalBodiesStillRequireDefinitionsBeforeExpressions/2 [输入 1]",
        "(import (rnrs)) (let () 0 (define x 42) x)",
        "error_any",
        "",
    );
    check(
        "TopLevelProgramTest#libraryAndInternalBodiesStillRequireDefinitionsBeforeExpressions/2 [输入 2]",
        "(import (rnrs)) (let () 0 (begin (define x 42)) x)",
        "error_any",
        "",
    );
    check(
        "TopLevelProgramTest#libraryAndInternalBodiesStillRequireDefinitionsBeforeExpressions/2 [输入 3]",
        "(import (rnrs)) (let () 0 (define-syntax m (syntax-rules () ((_) 42))) (m))",
        "error_any",
        "",
    );
    check(
        "TopLevelProgramTest#libraryAndInternalBodiesStillRequireDefinitionsBeforeExpressions/2 [输入 4]",
        "(import (rnrs)) (let () 0 (define-record-type item (fields value)) 42)",
        "error_any",
        "",
    );
}
#[test]
fn java_1307_toplevelprogramtest_libraryandinternalbodiesstillrequiredefinitionsbeforeexpressions_3()
 {
    check(
        "TopLevelProgramTest#libraryAndInternalBodiesStillRequireDefinitionsBeforeExpressions/3 [输入 1]",
        "(library (bad body) (export) (import (rnrs)) 0 (define x 42) x)\n(import (bad body))",
        "error",
        "compile",
    );
    check(
        "TopLevelProgramTest#libraryAndInternalBodiesStillRequireDefinitionsBeforeExpressions/3 [输入 2]",
        "(library (bad body) (export) (import (rnrs)) 0 (begin (define x 42)) x)\n(import (bad body))",
        "error",
        "compile",
    );
    check(
        "TopLevelProgramTest#libraryAndInternalBodiesStillRequireDefinitionsBeforeExpressions/3 [输入 3]",
        "(library (bad body) (export) (import (rnrs)) 0 (define-syntax m (syntax-rules () ((_) 42))) (m))\n(import (bad body))",
        "error",
        "compile",
    );
    check(
        "TopLevelProgramTest#libraryAndInternalBodiesStillRequireDefinitionsBeforeExpressions/3 [输入 4]",
        "(library (bad body) (export) (import (rnrs)) 0 (define-record-type item (fields value)) 42)\n(import (bad body))",
        "error",
        "compile",
    );
}
#[test]
fn java_1308_toplevelprogramtest_libraryandinternalbodiesstillrequiredefinitionsbeforeexpressions_4()
 {
    check(
        "TopLevelProgramTest#libraryAndInternalBodiesStillRequireDefinitionsBeforeExpressions/4 [输入 1]",
        "(library (bad body) (export) (import (rnrs)) 0 (define x 42) x)\n(import (bad body))",
        "error_any",
        "",
    );
    check(
        "TopLevelProgramTest#libraryAndInternalBodiesStillRequireDefinitionsBeforeExpressions/4 [输入 2]",
        "(library (bad body) (export) (import (rnrs)) 0 (begin (define x 42)) x)\n(import (bad body))",
        "error_any",
        "",
    );
    check(
        "TopLevelProgramTest#libraryAndInternalBodiesStillRequireDefinitionsBeforeExpressions/4 [输入 3]",
        "(library (bad body) (export) (import (rnrs)) 0 (define-syntax m (syntax-rules () ((_) 42))) (m))\n(import (bad body))",
        "error_any",
        "",
    );
    check(
        "TopLevelProgramTest#libraryAndInternalBodiesStillRequireDefinitionsBeforeExpressions/4 [输入 4]",
        "(library (bad body) (export) (import (rnrs)) 0 (define-record-type item (fields value)) 42)\n(import (bad body))",
        "error_any",
        "",
    );
}
#[test]
fn java_1309_toplevelprogramtest_syntacticbindingsdefinedlaterremainvisibleinearlierprocedurebodies_1()
 {
    check(
        "TopLevelProgramTest#syntacticBindingsDefinedLaterRemainVisibleInEarlierProcedureBodies/1",
        "(import (rnrs)) (define (get) (answer)) 0 (define-syntax answer (syntax-rules () ((_) 42))) (get)",
        "write",
        "42",
    );
}
#[test]
fn java_1310_transcodercontracttest_utf16codecconsumesonlytheencodingbomandpreservesthefirstdatascalar_1()
 {
    check(
        "TranscoderContractTest#utf16CodecConsumesOnlyTheEncodingBomAndPreservesTheFirstDataScalar/1 [输入 1]",
        "(import (rnrs) (rnrs eval)) (let* ((s \"A\") (tx (make-transcoder (utf-16-codec) (eol-style none)))) (string=? s (bytevector->string (string->bytevector s tx) tx)))",
        "write",
        "#t",
    );
    check(
        "TranscoderContractTest#utf16CodecConsumesOnlyTheEncodingBomAndPreservesTheFirstDataScalar/1 [输入 2]",
        "(import (rnrs) (rnrs eval)) (let* ((s \"\\xFEFF;A\") (tx (make-transcoder (utf-16-codec) (eol-style none)))) (string=? s (bytevector->string (string->bytevector s tx) tx)))",
        "write",
        "#t",
    );
    check(
        "TranscoderContractTest#utf16CodecConsumesOnlyTheEncodingBomAndPreservesTheFirstDataScalar/1 [输入 3]",
        "(import (rnrs) (rnrs eval)) (let* ((s \"\\xFEFF;\\xFEFF;A\") (tx (make-transcoder (utf-16-codec) (eol-style none)))) (string=? s (bytevector->string (string->bytevector s tx) tx)))",
        "write",
        "#t",
    );
    check(
        "TranscoderContractTest#utf16CodecConsumesOnlyTheEncodingBomAndPreservesTheFirstDataScalar/1 [输入 4]",
        "(import (rnrs) (rnrs eval)) (let* ((s \"\\xFEFF;\\x1F600;\\x10FFFF;\") (tx (make-transcoder (utf-16-codec) (eol-style none)))) (string=? s (bytevector->string (string->bytevector s tx) tx)))",
        "write",
        "#t",
    );
}
#[test]
fn java_1311_transcodercontracttest_utf16codecconsumesonlytheencodingbomandpreservesthefirstdatascalar_2()
 {
    check(
        "TranscoderContractTest#utf16CodecConsumesOnlyTheEncodingBomAndPreservesTheFirstDataScalar/2",
        "(import (rnrs) (rnrs eval)) (map char->integer (string->list (bytevector->string #vu8(254 255 254 255 0 65) (make-transcoder (utf-16-codec) (eol-style none)))))",
        "write",
        "(65279 65)",
    );
}
#[test]
fn java_1312_transcodercontracttest_utf16codecconsumesonlytheencodingbomandpreservesthefirstdatascalar_3()
 {
    check(
        "TranscoderContractTest#utf16CodecConsumesOnlyTheEncodingBomAndPreservesTheFirstDataScalar/3",
        "(import (rnrs) (rnrs eval)) (map char->integer (string->list (bytevector->string #vu8(255 254 255 254 65 0) (make-transcoder (utf-16-codec) (eol-style none)))))",
        "write",
        "(65279 65)",
    );
}
#[test]
fn java_1313_transcodercontracttest_utf16memoryportskeeprepeatedlookaheadandcharacterreadsinbothorders_1()
 {
    check(
        "TranscoderContractTest#utf16MemoryPortsKeepRepeatedLookaheadAndCharacterReadsInBothOrders/1 [输入 1]",
        "(import (rnrs) (rnrs eval)) (let ((p (open-bytevector-input-port #vu8(254 255 254 255 0 65) (make-transcoder (utf-16-codec) (eol-style none))))) (list (char->integer (lookahead-char p)) (char->integer (lookahead-char p)) (char->integer (get-char p)) (char->integer (get-char p)) (eof-object? (get-char p))))",
        "write",
        "(65279 65279 65279 65 #t)",
    );
    check(
        "TranscoderContractTest#utf16MemoryPortsKeepRepeatedLookaheadAndCharacterReadsInBothOrders/1 [输入 2]",
        "(import (rnrs) (rnrs eval)) (let ((p (open-bytevector-input-port #vu8(255 254 255 254 65 0) (make-transcoder (utf-16-codec) (eol-style none))))) (list (char->integer (lookahead-char p)) (char->integer (lookahead-char p)) (char->integer (get-char p)) (char->integer (get-char p)) (eof-object? (get-char p))))",
        "write",
        "(65279 65279 65279 65 #t)",
    );
}
#[test]
fn java_1314_transcodercontracttest_chunkedcustominputsharesthecodecwithoutdroppingdataorreplayingbytes_1()
 {
    check(
        "TranscoderContractTest#chunkedCustomInputSharesTheCodecWithoutDroppingDataOrReplayingBytes/1 [输入 1]",
        "(import (rnrs) (rnrs eval)) (let* ((raw (open-bytevector-input-port #vu8(254 255 254 255 0 65))) (binary (make-custom-binary-input-port \"octets\" (lambda (buffer start count) (let ((n (get-bytevector-n! raw buffer start (min count 1)))) (if (eof-object? n) 0 n))) #f #f #f)) (p (transcoded-port binary (make-transcoder (utf-16-codec) (eol-style none) (error-handling-mode ignore))))) (map char->integer (string->list (get-string-all p))))",
        "write",
        "(65279 65)",
    );
    check(
        "TranscoderContractTest#chunkedCustomInputSharesTheCodecWithoutDroppingDataOrReplayingBytes/1 [输入 2]",
        "(import (rnrs) (rnrs eval)) (let* ((raw (open-bytevector-input-port #vu8(254 255 254 255 0 65))) (binary (make-custom-binary-input-port \"octets\" (lambda (buffer start count) (let ((n (get-bytevector-n! raw buffer start (min count 1)))) (if (eof-object? n) 0 n))) #f #f #f)) (p (transcoded-port binary (make-transcoder (utf-16-codec) (eol-style none) (error-handling-mode replace))))) (map char->integer (string->list (get-string-all p))))",
        "write",
        "(65279 65)",
    );
    check(
        "TranscoderContractTest#chunkedCustomInputSharesTheCodecWithoutDroppingDataOrReplayingBytes/1 [输入 3]",
        "(import (rnrs) (rnrs eval)) (let* ((raw (open-bytevector-input-port #vu8(254 255 254 255 0 65))) (binary (make-custom-binary-input-port \"octets\" (lambda (buffer start count) (let ((n (get-bytevector-n! raw buffer start (min count 1)))) (if (eof-object? n) 0 n))) #f #f #f)) (p (transcoded-port binary (make-transcoder (utf-16-codec) (eol-style none) (error-handling-mode raise))))) (map char->integer (string->list (get-string-all p))))",
        "write",
        "(65279 65)",
    );
    check(
        "TranscoderContractTest#chunkedCustomInputSharesTheCodecWithoutDroppingDataOrReplayingBytes/1 [输入 4]",
        "(import (rnrs) (rnrs eval)) (let* ((raw (open-bytevector-input-port #vu8(255 254 255 254 65 0))) (binary (make-custom-binary-input-port \"octets\" (lambda (buffer start count) (let ((n (get-bytevector-n! raw buffer start (min count 1)))) (if (eof-object? n) 0 n))) #f #f #f)) (p (transcoded-port binary (make-transcoder (utf-16-codec) (eol-style none) (error-handling-mode ignore))))) (map char->integer (string->list (get-string-all p))))",
        "write",
        "(65279 65)",
    );
    check(
        "TranscoderContractTest#chunkedCustomInputSharesTheCodecWithoutDroppingDataOrReplayingBytes/1 [输入 5]",
        "(import (rnrs) (rnrs eval)) (let* ((raw (open-bytevector-input-port #vu8(255 254 255 254 65 0))) (binary (make-custom-binary-input-port \"octets\" (lambda (buffer start count) (let ((n (get-bytevector-n! raw buffer start (min count 1)))) (if (eof-object? n) 0 n))) #f #f #f)) (p (transcoded-port binary (make-transcoder (utf-16-codec) (eol-style none) (error-handling-mode replace))))) (map char->integer (string->list (get-string-all p))))",
        "write",
        "(65279 65)",
    );
    check(
        "TranscoderContractTest#chunkedCustomInputSharesTheCodecWithoutDroppingDataOrReplayingBytes/1 [输入 6]",
        "(import (rnrs) (rnrs eval)) (let* ((raw (open-bytevector-input-port #vu8(255 254 255 254 65 0))) (binary (make-custom-binary-input-port \"octets\" (lambda (buffer start count) (let ((n (get-bytevector-n! raw buffer start (min count 1)))) (if (eof-object? n) 0 n))) #f #f #f)) (p (transcoded-port binary (make-transcoder (utf-16-codec) (eol-style none) (error-handling-mode raise))))) (map char->integer (string->list (get-string-all p))))",
        "write",
        "(65279 65)",
    );
}
#[test]
fn java_1315_transcodercontracttest_emptyinputsinglebomandbomlessdatakeeptheirdistinctmeanings_1() {
    check(
        "TranscoderContractTest#emptyInputSingleBomAndBomlessDataKeepTheirDistinctMeanings/1 [输入 1]",
        "(import (rnrs) (rnrs eval)) (list (string-length (bytevector->string #vu8() (make-transcoder (utf-16-codec) (eol-style none)))) (eof-object? (get-char (open-bytevector-input-port #vu8() (make-transcoder (utf-16-codec) (eol-style none))))))",
        "write",
        "(0 #t)",
    );
    check(
        "TranscoderContractTest#emptyInputSingleBomAndBomlessDataKeepTheirDistinctMeanings/1 [输入 2]",
        "(import (rnrs) (rnrs eval)) (list (string-length (bytevector->string #vu8(254 255) (make-transcoder (utf-16-codec) (eol-style none)))) (eof-object? (get-char (open-bytevector-input-port #vu8(254 255) (make-transcoder (utf-16-codec) (eol-style none))))))",
        "write",
        "(0 #t)",
    );
    check(
        "TranscoderContractTest#emptyInputSingleBomAndBomlessDataKeepTheirDistinctMeanings/1 [输入 3]",
        "(import (rnrs) (rnrs eval)) (list (string-length (bytevector->string #vu8(255 254) (make-transcoder (utf-16-codec) (eol-style none)))) (eof-object? (get-char (open-bytevector-input-port #vu8(255 254) (make-transcoder (utf-16-codec) (eol-style none))))))",
        "write",
        "(0 #t)",
    );
}
#[test]
fn java_1316_transcodercontracttest_emptyinputsinglebomandbomlessdatakeeptheirdistinctmeanings_2() {
    check(
        "TranscoderContractTest#emptyInputSingleBomAndBomlessDataKeepTheirDistinctMeanings/2",
        "(import (rnrs) (rnrs eval)) (map char->integer (string->list (bytevector->string #vu8(0 65 254 255 0 66) (make-transcoder (utf-16-codec) (eol-style none)))))",
        "write",
        "(65 65279 66)",
    );
}
#[test]
fn java_1317_transcodercontracttest_utf8stillconsumesexactlyoneleadingbomandlatin1treatsallbytesasdata_1()
 {
    check(
        "TranscoderContractTest#utf8StillConsumesExactlyOneLeadingBomAndLatin1TreatsAllBytesAsData/1",
        "(import (rnrs) (rnrs eval)) (map char->integer (string->list (bytevector->string #vu8(239 187 191 239 187 191 65) (make-transcoder (utf-8-codec) (eol-style none)))))",
        "write",
        "(65279 65)",
    );
}
#[test]
fn java_1318_transcodercontracttest_utf8stillconsumesexactlyoneleadingbomandlatin1treatsallbytesasdata_2()
 {
    check(
        "TranscoderContractTest#utf8StillConsumesExactlyOneLeadingBomAndLatin1TreatsAllBytesAsData/2",
        "(import (rnrs) (rnrs eval)) (map char->integer (string->list (bytevector->string #vu8(239 187 191 65) (make-transcoder (latin-1-codec) (eol-style none)))))",
        "write",
        "(239 187 191 65)",
    );
}
#[test]
fn java_1319_transcodercontracttest_predefinedcodecsandeverytranscoderoptionretaintheiridentityanddefaults_1()
 {
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/1",
        "(import (rnrs) (rnrs eval)) (list (eqv? (latin-1-codec) (latin-1-codec)) (eqv? (utf-8-codec) (utf-8-codec)) (eqv? (utf-16-codec) (utf-16-codec)))",
        "write",
        "(#t #t #t)",
    );
}
#[test]
fn java_1320_transcodercontracttest_predefinedcodecsandeverytranscoderoptionretaintheiridentityanddefaults_2()
 {
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 1]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style none) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t none ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 2]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style none) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t none replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 3]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style none) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t none raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 4]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style lf) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t lf ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 5]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style lf) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t lf replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 6]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style lf) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t lf raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 7]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style cr) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t cr ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 8]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style cr) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t cr replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 9]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style cr) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t cr raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 10]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style crlf) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t crlf ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 11]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style crlf) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t crlf replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 12]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style crlf) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t crlf raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 13]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style nel) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t nel ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 14]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style nel) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t nel replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 15]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style nel) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t nel raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 16]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style crnel) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t crnel ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 17]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style crnel) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t crnel replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 18]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style crnel) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t crnel raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 19]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style ls) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t ls ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 20]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style ls) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t ls replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 21]",
        "(import (rnrs) (rnrs eval)) (let* ((c (latin-1-codec)) (tx (make-transcoder c (eol-style ls) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t ls raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 22]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style none) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t none ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 23]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style none) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t none replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 24]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style none) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t none raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 25]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style lf) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t lf ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 26]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style lf) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t lf replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 27]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style lf) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t lf raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 28]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style cr) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t cr ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 29]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style cr) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t cr replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 30]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style cr) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t cr raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 31]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style crlf) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t crlf ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 32]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style crlf) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t crlf replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 33]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style crlf) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t crlf raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 34]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style nel) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t nel ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 35]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style nel) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t nel replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 36]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style nel) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t nel raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 37]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style crnel) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t crnel ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 38]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style crnel) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t crnel replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 39]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style crnel) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t crnel raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 40]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style ls) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t ls ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 41]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style ls) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t ls replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 42]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-8-codec)) (tx (make-transcoder c (eol-style ls) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t ls raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 43]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style none) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t none ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 44]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style none) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t none replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 45]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style none) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t none raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 46]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style lf) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t lf ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 47]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style lf) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t lf replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 48]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style lf) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t lf raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 49]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style cr) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t cr ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 50]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style cr) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t cr replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 51]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style cr) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t cr raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 52]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style crlf) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t crlf ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 53]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style crlf) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t crlf replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 54]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style crlf) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t crlf raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 55]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style nel) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t nel ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 56]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style nel) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t nel replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 57]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style nel) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t nel raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 58]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style crnel) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t crnel ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 59]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style crnel) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t crnel replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 60]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style crnel) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t crnel raise)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 61]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style ls) (error-handling-mode ignore)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t ls ignore)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 62]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style ls) (error-handling-mode replace)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t ls replace)",
    );
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/2 [输入 63]",
        "(import (rnrs) (rnrs eval)) (let* ((c (utf-16-codec)) (tx (make-transcoder c (eol-style ls) (error-handling-mode raise)))) (list (eqv? c (transcoder-codec tx)) (transcoder-eol-style tx) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t ls raise)",
    );
}
#[test]
fn java_1321_transcodercontracttest_predefinedcodecsandeverytranscoderoptionretaintheiridentityanddefaults_3()
 {
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/3",
        "(import (rnrs) (rnrs eval)) (let ((tx (make-transcoder (utf-8-codec)))) (list (eq? (native-eol-style) (transcoder-eol-style tx)) (transcoder-error-handling-mode tx)))",
        "write",
        "(#t replace)",
    );
}
#[test]
fn java_1322_transcodercontracttest_predefinedcodecsandeverytranscoderoptionretaintheiridentityanddefaults_4()
 {
    check(
        "TranscoderContractTest#predefinedCodecsAndEveryTranscoderOptionRetainTheirIdentityAndDefaults/4",
        "(import (rnrs) (rnrs eval)) (let ((lf #f) (crlf #f) (raise #f)) (list (eol-style lf) (eol-style crlf) (error-handling-mode raise)))",
        "write",
        "(lf crlf raise)",
    );
}
#[test]
fn java_1323_transcodercontracttest_alleolstylesnormalizeinputandonlyrewriteoutputlinefeeds_1() {
    check(
        "TranscoderContractTest#allEolStylesNormalizeInputAndOnlyRewriteOutputLinefeeds/1 [输入 1]",
        "(import (rnrs) (rnrs eval)) (string=? \"A\\nB\\nC\\nD\\nE\\nF\\n\" (bytevector->string (string->utf8 \"A\\rB\\r\\nC\\x85;D\\r\\x85;E\\x2028;F\\n\") (make-transcoder (utf-8-codec) (eol-style lf))))",
        "write",
        "#t",
    );
    check(
        "TranscoderContractTest#allEolStylesNormalizeInputAndOnlyRewriteOutputLinefeeds/1 [输入 2]",
        "(import (rnrs) (rnrs eval)) (string=? \"A\\nB\\nC\\nD\\nE\\nF\\n\" (bytevector->string (string->utf8 \"A\\rB\\r\\nC\\x85;D\\r\\x85;E\\x2028;F\\n\") (make-transcoder (utf-8-codec) (eol-style cr))))",
        "write",
        "#t",
    );
    check(
        "TranscoderContractTest#allEolStylesNormalizeInputAndOnlyRewriteOutputLinefeeds/1 [输入 3]",
        "(import (rnrs) (rnrs eval)) (string=? \"A\\nB\\nC\\nD\\nE\\nF\\n\" (bytevector->string (string->utf8 \"A\\rB\\r\\nC\\x85;D\\r\\x85;E\\x2028;F\\n\") (make-transcoder (utf-8-codec) (eol-style crlf))))",
        "write",
        "#t",
    );
    check(
        "TranscoderContractTest#allEolStylesNormalizeInputAndOnlyRewriteOutputLinefeeds/1 [输入 4]",
        "(import (rnrs) (rnrs eval)) (string=? \"A\\nB\\nC\\nD\\nE\\nF\\n\" (bytevector->string (string->utf8 \"A\\rB\\r\\nC\\x85;D\\r\\x85;E\\x2028;F\\n\") (make-transcoder (utf-8-codec) (eol-style nel))))",
        "write",
        "#t",
    );
    check(
        "TranscoderContractTest#allEolStylesNormalizeInputAndOnlyRewriteOutputLinefeeds/1 [输入 5]",
        "(import (rnrs) (rnrs eval)) (string=? \"A\\nB\\nC\\nD\\nE\\nF\\n\" (bytevector->string (string->utf8 \"A\\rB\\r\\nC\\x85;D\\r\\x85;E\\x2028;F\\n\") (make-transcoder (utf-8-codec) (eol-style crnel))))",
        "write",
        "#t",
    );
    check(
        "TranscoderContractTest#allEolStylesNormalizeInputAndOnlyRewriteOutputLinefeeds/1 [输入 6]",
        "(import (rnrs) (rnrs eval)) (string=? \"A\\nB\\nC\\nD\\nE\\nF\\n\" (bytevector->string (string->utf8 \"A\\rB\\r\\nC\\x85;D\\r\\x85;E\\x2028;F\\n\") (make-transcoder (utf-8-codec) (eol-style ls))))",
        "write",
        "#t",
    );
}
#[test]
fn java_1324_transcodercontracttest_alleolstylesnormalizeinputandonlyrewriteoutputlinefeeds_2() {
    check(
        "TranscoderContractTest#allEolStylesNormalizeInputAndOnlyRewriteOutputLinefeeds/2",
        "(import (rnrs) (rnrs eval)) (string=? \"A\\rB\\r\\nC\\x85;D\\r\\x85;E\\x2028;F\\n\" (bytevector->string (string->utf8 \"A\\rB\\r\\nC\\x85;D\\r\\x85;E\\x2028;F\\n\") (make-transcoder (utf-8-codec) (eol-style none))))",
        "write",
        "#t",
    );
}
#[test]
fn java_1325_unicodecontracttest_normalizationsatisfiescanonicalcompatibilityandidempotenceidentities_2()
 {
    check(
        "UnicodeContractTest#normalizationSatisfiesCanonicalCompatibilityAndIdempotenceIdentities/2",
        "(import (rnrs) (rnrs mutable-strings)) (map (lambda (f) (map char->integer (string->list (f \"A\\x30A;\\x301;\")))) (list string-normalize-nfd string-normalize-nfc string-normalize-nfkd string-normalize-nfkc))",
        "write",
        "((65 778 769) (506) (65 778 769) (506))",
    );
}
#[test]
fn java_1326_unicodecontracttest_characterandstringfoldinghavedistinctexpansionandnoimplicitnormalization_1()
 {
    check(
        "UnicodeContractTest#characterAndStringFoldingHaveDistinctExpansionAndNoImplicitNormalization/1",
        "(import (rnrs) (rnrs mutable-strings)) (list (char->integer (char-foldcase #\\xDF)) (map char->integer (string->list (string-foldcase \"\\xDF;\"))) (char-ci=? #\\xDF #\\s) (string-ci=? \"\\xDF;\" \"SS\") (string-ci=? \"\\xE9;\" \"e\\x301;\") (char-ci<? #\\xE000 #\\x10000) (string-ci<? \"\\xE000;\" \"\\x10000;\"))",
        "write",
        "(223 (115 115) #f #t #f #t #t)",
    );
}
#[test]
fn java_1327_unicodelibrarytest_titlecaseusesdefaultmidletterincludingallcolonforms_1() {
    check(
        "UnicodeLibraryTest#titlecaseUsesDefaultMidLetterIncludingAllColonForms/1",
        "(import (rnrs)) (map string-titlecase (list \"a:A\" \"a:\\x308;A\" \"a\\xFE55;A\" \"a\\xFF1A;A\" \"a:a:\" \"a:a,a\"))",
        "write",
        "(\"A:a\" \"A:̈a\" \"A﹕a\" \"A：a\" \"A:a:\" \"A:a,A\")",
    );
}
#[test]
fn java_1328_unicodelibrarytest_titlecasekeepsseparatewordsandoriginalsigmacontext_1() {
    check(
        "UnicodeLibraryTest#titlecaseKeepsSeparateWordsAndOriginalSigmaContext/1",
        "(import (rnrs)) (map string-titlecase (list \"a::A\" \"a:1A\" \"a.\\x3A3;\" \"a:\\x3A3;\" \"a:\\x3A3;A\"))",
        "write",
        "(\"A::A\" \"A:1A\" \"A.ς\" \"A:ς\" \"A:σa\")",
    );
}
#[test]
fn java_1329_unicodelibrarytest_titlecaseselectscasedcombiningcharactersatthestartofwords_1() {
    check(
        "UnicodeLibraryTest#titlecaseSelectsCasedCombiningCharactersAtTheStartOfWords/1",
        "(import (rnrs)) (map (lambda (text) (map char->integer (string->list (string-titlecase text)))) (list \"\\x345;\" \"\\x345;A\" \"a \\x345;B\" \"\\x345;\\x301;\"))",
        "write",
        "((921) (921 65) (65 32 921 66) (921 769))",
    );
}
#[test]
fn java_1330_unicodelibrarytest_titlecasecombiningselectionrespectswordandcaseignorablecontext_1() {
    check(
        "UnicodeLibraryTest#titlecaseCombiningSelectionRespectsWordAndCaseIgnorableContext/1",
        "(import (rnrs)) (map (lambda (text) (map char->integer (string->list (string-titlecase text)))) (list \"a\\x345;B\" \"1\\x345;A\" \"'\\x345;A\" \"\\x301;\\x345;A\"))",
        "write",
        "((65 837 98) (49 921 97) (39 921 65) (769 921 65))",
    );
}
#[test]
fn java_1331_unicodelibrarytest_simplecharactermappingsdonotexpandandfoldturkiccharactersindependently_1()
 {
    check(
        "UnicodeLibraryTest#simpleCharacterMappingsDoNotExpandAndFoldTurkicCharactersIndependently/1",
        "(import (rnrs)) (map char->integer (list (char-upcase #\\i) (char-downcase #\\I) (char-titlecase #\\i) (char-foldcase #\\I) (char-upcase #\\xDF) (char-titlecase #\\xDF) (char-foldcase #\\xDF) (char-foldcase #\\x3A3) (char-foldcase #\\x3C2) (char-foldcase #\\x130) (char-foldcase #\\x131)))",
        "write",
        "(73 105 73 105 223 223 223 963 963 304 305)",
    );
}
#[test]
fn java_1332_unicodelibrarytest_simplecharactermappingsdonotexpandandfoldturkiccharactersindependently_2()
 {
    check(
        "UnicodeLibraryTest#simpleCharacterMappingsDoNotExpandAndFoldTurkicCharactersIndependently/2",
        "(import (rnrs)) (map char->integer (list (char-upcase #\\x1F600) (char-upcase #\\x10428) (char-downcase #\\x10400) (char-titlecase #\\x1C6)))",
        "write",
        "(128512 66560 66600 453)",
    );
}
#[test]
fn java_1333_unicodelibrarytest_categoriesusebinarypropertiesandincludenondecimalnumericcharacters_1()
 {
    check(
        "UnicodeLibraryTest#categoriesUseBinaryPropertiesAndIncludeNonDecimalNumericCharacters/1",
        "(import (rnrs)) (list (char-alphabetic? #\\x345) (char-numeric? #\\xBD) (char-numeric? #\\x56DB) (char-whitespace? #\\xA0) (char-whitespace? #\\x85) (char-upper-case? #\\x2160) (char-lower-case? #\\xAA) (char-title-case? #\\x1C5) (char-title-case? #\\I))",
        "write",
        "(#t #t #t #t #t #t #t #t #f)",
    );
}
#[test]
fn java_1334_unicodelibrarytest_categoriesusebinarypropertiesandincludenondecimalnumericcharacters_2()
 {
    check(
        "UnicodeLibraryTest#categoriesUseBinaryPropertiesAndIncludeNonDecimalNumericCharacters/2",
        "(import (rnrs)) (map char-general-category '(#\\a #\\space #\\x10FFFF #\\x1F600 #\\xE000))",
        "write",
        "(Ll Zs Cn So Co)",
    );
}
#[test]
fn java_1335_unicodelibrarytest_fullstringcasinghandlesexpansionandcontextualfinalsigma_1() {
    check(
        "UnicodeLibraryTest#fullStringCasingHandlesExpansionAndContextualFinalSigma/1",
        "(import (rnrs)) (list (string-upcase \"Stra\\xDF;e\") (string-foldcase \"Stra\\xDF;e\") (string-foldcase \"\\x130;\") (string-upcase \"\\x131;\") (string-downcase \"\\x3A3;\") (string-downcase \"\\x3A7;\\x391;\\x39F;\\x3A3;\\x3A3;\"))",
        "write",
        "(\"STRASSE\" \"strasse\" \"i̇\" \"I\" \"σ\" \"χαοσς\")",
    );
}
#[test]
fn java_1336_unicodelibrarytest_titlecaseusesunicodewordboundaries_1() {
    check(
        "UnicodeLibraryTest#titlecaseUsesUnicodeWordBoundaries/1",
        "(import (rnrs)) (list (string-titlecase \"kNock KNoCK\") (string-titlecase \"who's there?\") (string-titlecase \"r6rs\") (string-titlecase \"\\xDF;\"))",
        "write",
        "(\"Knock Knock\" \"Who's There?\" \"R6rs\" \"Ss\")",
    );
}
#[test]
fn java_1337_unicodelibrarytest_comparisonsfoldfullyanduseunicodescalarorder_1() {
    check(
        "UnicodeLibraryTest#comparisonsFoldFullyAndUseUnicodeScalarOrder/1",
        "(import (rnrs)) (list (char-ci=? #\\x3C2 #\\x3C3 #\\x3A3) (char-ci<=? #\\a #\\A #\\B) (char-ci<? #\\z #\\Z) (char-ci>? #\\Z #\\a) (char-ci>=? #\\Z #\\z) (string-ci=? \"Stra\\xDF;e\" \"STRASSE\" \"strasse\") (string-ci<=? \"A\" \"a\" \"B\") (string-ci<? \"z\" \"Z\") (string-ci>? \"\\x10000;\" \"\\xE000;\") (string-ci=? \"\\xE9;\" \"e\\x301;\") (char-ci=? #\\x130 #\\i) (string-ci>=? \"Z\" \"z\"))",
        "write",
        "(#t #t #f #t #t #t #t #f #t #f #f #t)",
    );
}
#[test]
fn java_1338_unicodelibrarytest_normalizationhandlescanonicalcompatibilityandsupplementarycharacters_1()
 {
    check(
        "UnicodeLibraryTest#normalizationHandlesCanonicalCompatibilityAndSupplementaryCharacters/1",
        "(import (rnrs)) (list (string-normalize-nfd \"\\xE9;\") (string-normalize-nfc \"e\\x301;\") (string-normalize-nfkd \"\\xFB03;\") (string-normalize-nfkc \"\\xFF21;\") (string-normalize-nfc \"\\x1100;\\x1161;\\x11A8;\") (string-normalize-nfd \"\\x1F600;\"))",
        "write",
        "(\"é\" \"é\" \"ffi\" \"A\" \"각\" \"😀\")",
    );
}
#[test]
fn java_1339_unicodelibrarytest_casingisindependentoftheprocesslocale_1() {
    check(
        "UnicodeLibraryTest#casingIsIndependentOfTheProcessLocale/1",
        "(import (rnrs)) (list (string-upcase \"i\") (string-downcase \"I\") (string-ci=? \"I\" \"i\"))",
        "write",
        "(\"I\" \"i\" #t)",
    );
}
#[test]
fn java_1340_unicodelibrarytest_unicoderesultsaremutablewithoutmodifyingtheinput_1() {
    check(
        "UnicodeLibraryTest#unicodeResultsAreMutableWithoutModifyingTheInput/1",
        "(import (rnrs) (rnrs mutable-strings)) (define input \"ABC\") (define result (string-downcase input)) (string-set! result 0 #\\x) (list input result)",
        "write",
        "(\"ABC\" \"xbc\")",
    );
}
#[test]
fn java_1341_unicodelibrarytest_wrongtypesandeveryargumentofcomparisonsarechecked_1() {
    check(
        "UnicodeLibraryTest#wrongTypesAndEveryArgumentOfComparisonsAreChecked/1 [输入 1]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (char-upcase 1))",
        "write",
        "#t",
    );
    check(
        "UnicodeLibraryTest#wrongTypesAndEveryArgumentOfComparisonsAreChecked/1 [输入 2]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (char-numeric? \"1\"))",
        "write",
        "#t",
    );
    check(
        "UnicodeLibraryTest#wrongTypesAndEveryArgumentOfComparisonsAreChecked/1 [输入 3]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (string-foldcase 'x))",
        "write",
        "#t",
    );
    check(
        "UnicodeLibraryTest#wrongTypesAndEveryArgumentOfComparisonsAreChecked/1 [输入 4]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (char-ci<? #\\z #\\a 1))",
        "write",
        "#t",
    );
    check(
        "UnicodeLibraryTest#wrongTypesAndEveryArgumentOfComparisonsAreChecked/1 [输入 5]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (string-ci<? \"z\" \"a\" 1))",
        "write",
        "#t",
    );
    check(
        "UnicodeLibraryTest#wrongTypesAndEveryArgumentOfComparisonsAreChecked/1 [输入 6]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (string-normalize-nfc #f))",
        "write",
        "#t",
    );
    check(
        "UnicodeLibraryTest#wrongTypesAndEveryArgumentOfComparisonsAreChecked/1 [输入 7]",
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t)) (char-ci=? #\\a))",
        "write",
        "#t",
    );
}
#[test]
fn java_1342_unicodelibrarytest_caseinsensitivehashusesthesamefoldascomparison_1() {
    check(
        "UnicodeLibraryTest#caseInsensitiveHashUsesTheSameFoldAsComparison/1",
        "(import (rnrs)) (define h (make-hashtable string-ci-hash string-ci=?)) (hashtable-set! h \"Stra\\xDF;e\" 7) (hashtable-update! h \"STRASSE\" (lambda (n) (+ n 1)) 0) (list (= (string-ci-hash \"Stra\\xDF;e\") (string-ci-hash \"STRASSE\")) (= (string-hash \"abc\") (string-hash (string #\\a #\\b #\\c))) (hashtable-ref h \"strasse\" #f) (hashtable-size h))",
        "write",
        "(#t #t 8 1)",
    );
}
#[test]
fn java_1343_verifiertest_dynamicschemetypeandvaluecountfailuresstayruntimeassertions_1() {
    check(
        "VerifierTest#dynamicSchemeTypeAndValueCountFailuresStayRuntimeAssertions/1",
        "(import (rnrs)) (guard (c ((assertion-violation? c) 'caught)) (42))",
        "write",
        "caught",
    );
}
#[test]
fn java_1344_verifiertest_dynamicschemetypeandvaluecountfailuresstayruntimeassertions_2() {
    check(
        "VerifierTest#dynamicSchemeTypeAndValueCountFailuresStayRuntimeAssertions/2",
        "(import (rnrs)) (guard (c ((assertion-violation? c) 'caught)) (+ (values 1 2) 3))",
        "write",
        "caught",
    );
}
#[test]
fn java_1345_verifiertest_dynamicschemetypeandvaluecountfailuresstayruntimeassertions_3() {
    check(
        "VerifierTest#dynamicSchemeTypeAndValueCountFailuresStayRuntimeAssertions/3",
        "((case-lambda (() 0) ((x) x)) 3)",
        "write",
        "3",
    );
}
#[test]
fn java_1346_zeroexponentiationtest_exactzerowithpositiverealcomplexexponentsiszero_1() {
    check(
        "ZeroExponentiationTest#exactZeroWithPositiveRealComplexExponentsIsZero/1",
        "(import (rnrs)) (for-all (lambda (z) (let ((n (expt 0 z))) (and (= n 0) (exact? n)))) '(1+i 1-i 1.0+1.0i 1.0-1.0i 5+.0000312i))",
        "write",
        "#t",
    );
}
#[test]
fn java_1347_zeroexponentiationtest_constructedzerosandrealexponentsusethesamepath_1() {
    check(
        "ZeroExponentiationTest#constructedZerosAndRealExponentsUseTheSamePath/1",
        "(import (rnrs)) (for-all (lambda (base) (for-all (lambda (z) (= (expt base z) 0)) '(1 1/2 1.0 1+i 1-i))) (list 0 0/7 #e0.0 0+0i (make-rectangular 0 0) (exact -0.0)))",
        "write",
        "#t",
    );
}
#[test]
fn java_1348_zeroexponentiationtest_positiveexactrealcomponentsarenotroundedtozero_1() {
    check(
        "ZeroExponentiationTest#positiveExactRealComponentsAreNotRoundedToZero/1",
        "(import (rnrs)) (let ((tiny (expt 10 -400))) (for-all (lambda (z) (= (expt 0 z) 0)) (list tiny (make-rectangular tiny 1) (make-rectangular tiny -1))))",
        "write",
        "#t",
    );
}
#[test]
fn java_1349_zeroexponentiationtest_inexactandsignedcomplexzerobasesreturninexactresults_1() {
    check(
        "ZeroExponentiationTest#inexactAndSignedComplexZeroBasesReturnInexactResults/1",
        "(import (rnrs)) (for-all (lambda (base) (for-all (lambda (z) (let ((n (expt base z))) (and (= n 0) (inexact? n)))) '(1 1/2 1+i 1-i 1.0+1.0i))) '(0.0 -0.0 0.0+0.0i 0.0-0.0i -0.0+0.0i -0.0-0.0i))",
        "write",
        "#t",
    );
}
#[test]
fn java_1350_zeroexponentiationtest_zeroexponentspreserveexactintegerrequirements_1() {
    check(
        "ZeroExponentiationTest#zeroExponentsPreserveExactIntegerRequirements/1",
        "(import (rnrs)) (list (expt 0 0) (expt 0 0.0) (expt 0.0 0) (expt 0.0 0.0))",
        "write",
        "(1 1.0 1.0 1.0)",
    );
}
#[test]
fn java_1351_zeroexponentiationtest_zeroexponentspreserveexactintegerrequirements_2() {
    check(
        "ZeroExponentiationTest#zeroExponentsPreserveExactIntegerRequirements/2",
        "(import (rnrs)) (for-all (lambda (base) (for-all (lambda (power) (= (expt base power) 1)) '(0 0.0 -0.0 0.0+0.0i 0.0-0.0i))) '(0 0.0 -0.0 0.0+0.0i 0.0-0.0i))",
        "write",
        "#t",
    );
}
#[test]
fn java_1352_zeroexponentiationtest_undefinedzeropowersusethepermittedimplementationrestrictioncondition_1()
 {
    check(
        "ZeroExponentiationTest#undefinedZeroPowersUseThePermittedImplementationRestrictionCondition/1",
        "(import (rnrs)) (for-all (lambda (base) (for-all (lambda (z) (guard (c ((implementation-restriction-violation? c) (not (assertion-violation? c))) (else #f)) (expt base z) #f)) '(-1 -1/2 -1.0 -1+i +i -i +nan.0))) '(0 0.0 0.0-0.0i))",
        "write",
        "#t",
    );
}
#[test]
fn java_1353_zeroexponentiationtest_undefinedzeropowersusethepermittedimplementationrestrictioncondition_2()
 {
    check(
        "ZeroExponentiationTest#undefinedZeroPowersUseThePermittedImplementationRestrictionCondition/2",
        "(import (rnrs)) (let ((events '())) (let ((answer (guard (c ((implementation-restriction-violation? c) #t) (else #f)) (dynamic-wind (lambda () (set! events (cons 'before events))) (lambda () (expt 0 +i)) (lambda () (set! events (cons 'after events))))))) (list answer (reverse events))))",
        "write",
        "(#t (before after))",
    );
}
#[test]
fn java_1354_zeroexponentiationtest_typefailuresandunhandledrestrictionskeeptheirsourceandenginereuse_1()
 {
    check(
        "ZeroExponentiationTest#typeFailuresAndUnhandledRestrictionsKeepTheirSourceAndEngineReuse/1 [输入 1]",
        "(import (rnrs))\n(expt 0 #f)",
        "error_any",
        "",
    );
    check(
        "ZeroExponentiationTest#typeFailuresAndUnhandledRestrictionsKeepTheirSourceAndEngineReuse/1 [输入 2]",
        "(import (rnrs))\n(expt #f 0)",
        "error_any",
        "",
    );
    check(
        "ZeroExponentiationTest#typeFailuresAndUnhandledRestrictionsKeepTheirSourceAndEngineReuse/1 [输入 3]",
        "(import (rnrs))\n(expt 0 -1)",
        "error_any",
        "",
    );
}
#[test]
fn java_1355_zeroexponentiationtest_typefailuresandunhandledrestrictionskeeptheirsourceandenginereuse_5()
 {
    check(
        "ZeroExponentiationTest#typeFailuresAndUnhandledRestrictionsKeepTheirSourceAndEngineReuse/5 [输入 1]",
        "(import (rnrs)) (+ 40 2)",
        "write",
        "42",
    );
    check(
        "ZeroExponentiationTest#typeFailuresAndUnhandledRestrictionsKeepTheirSourceAndEngineReuse/5 [输入 2]",
        "(import (rnrs)) (+ 40 2)",
        "write",
        "42",
    );
    check(
        "ZeroExponentiationTest#typeFailuresAndUnhandledRestrictionsKeepTheirSourceAndEngineReuse/5 [输入 3]",
        "(import (rnrs)) (+ 40 2)",
        "write",
        "42",
    );
}
#[test]
fn java_1356_zeroexponentiationtest_renamedimportsdynamicevaluationandnonzeropowersremainusable_1()
{
    check(
        "ZeroExponentiationTest#renamedImportsDynamicEvaluationAndNonzeroPowersRemainUsable/1",
        "(import (rnrs) (rename (only (rnrs base) expt) (expt power))) (= (power 0 1+i) 0)",
        "write",
        "#t",
    );
}
#[test]
fn java_1357_zeroexponentiationtest_renamedimportsdynamicevaluationandnonzeropowersremainusable_2()
{
    check(
        "ZeroExponentiationTest#renamedImportsDynamicEvaluationAndNonzeroPowersRemainUsable/2",
        "(import (rnrs) (rnrs eval)) (= (eval '(expt 0 1+i) (environment '(rnrs))) 0)",
        "write",
        "#t",
    );
}
#[test]
fn java_1358_zeroexponentiationtest_renamedimportsdynamicevaluationandnonzeropowersremainusable_3()
{
    check(
        "ZeroExponentiationTest#renamedImportsDynamicEvaluationAndNonzeroPowersRemainUsable/3",
        "(import (rnrs)) (list (expt 5 3) (expt 5 -3) (expt 5 0) (expt 0 5) (= (expt 1+i 2) 0+2i) (< (magnitude (- (expt -1 0.5) +i)) 1e-12))",
        "write",
        "(125 1/125 1 0 #t #t)",
    );
}
