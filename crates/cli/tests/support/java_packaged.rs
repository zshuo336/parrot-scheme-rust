// 从冻结 Java AST 生成；未知语句保留未迁移，禁止手工删除失败用例。
use super::Packaged;
#[test]
fn java_packaged_00() {
    let fixture = Packaged::new();
    fixture.source("minmax.ss", "(import (rnrs) (rnrs eval)) (write (list (guard (c ((assertion-violation? c) #t) (else #f)) (min +nan.0 #f) #f) (guard (c ((assertion-violation? c) #t) (else #f)) (eval '(max 1 +nan.0 'bad) (environment '(rnrs))) #f) (nan? (max 1 +nan.0 2)))) (newline)");
    fixture.execute(0, "", "", "(#t #t #t)\n", &["$file:minmax.ss"], &[], &[]);
}
#[test]
fn java_packaged_01() {
    let fixture = Packaged::new();
    fixture.source("literal.sls", "(library (literal) (export q) (import (rnrs)) (define-syntax q (syntax-rules () ((_ x) `((1 2) ,x 4)))))");
    fixture.source("literal.ss", "(import (rnrs) (rnrs mutable-pairs) (rnrs eval) (literal)) (define (protected? p) (guard (c ((assertion-violation? c) #t) (else #f)) (set-car! p 9) #f)) (write (list (q 3) (protected? (car (q 3))) (protected? (cddr (q 3))) (protected? (eval '(car `((1 2) ,3)) (environment '(rnrs)))))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "(((1 2) 3 4) #t #t #t)\n",
        &["--library", "$file:literal.sls", "$file:literal.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_02() {
    let fixture = Packaged::new();
    fixture.source("text.ss", "(import (rnrs)) (write (char->integer (string-ref (utf16->string #vu8(254 255) 'little #t) 0))) (newline) (write (let ((p (make-custom-textual-input-port \"p\" (lambda args 0) (lambda () 'private) #f #f))) (call-with-string-output-port (lambda (out) (write (port-position p) out))))) (newline) (write (call-with-values (lambda () (div-and-mod 17 +inf.0)) (lambda (q r) (and (nan? q) (nan? r) (eqv? (+ -0.0 -0.0) -0.0) (eqv? (- 0.0) -0.0))))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "65534\n\"#<custom-port-position>\"\n#t\n",
        &["$file:text.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_03() {
    let fixture = Packaged::new();
    fixture.source("external.sls", "(library (external) (export run) (import (rnrs)) (define (run) (let ((v (make-bytevector 2))) (bytevector-fill! v -1) (list `((unquote 1 2) (unquote-splicing '(3) '(4))) v (bitwise-arithmetic-shift-right -42 (expt 2 1000)) (guard (c ((implementation-restriction-violation? c) #t)) (fx- (least-fixnum)))))))");
    fixture.source("external.ss", "(import (rnrs) (rnrs eval) (external)) (write (run)) (newline) (write (eval '`#((unquote) (unquote 5 6) (unquote-splicing '(7) '(8))) (environment '(rnrs)))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "((1 2 3 4) #vu8(255 255) -1 #t)\n#(5 6 7 8)\n",
        &["--library", "$file:external.sls", "$file:external.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_04() {
    let fixture = Packaged::new();
    fixture.source("unicode-table.ss", "(import (rnrs)) (define h (make-hashtable string-ci-hash string-ci=?)) (hashtable-set! h \"Stra\\xDF;e\" 1) (hashtable-update! h \"STRASSE\" (lambda (n) (fx+ n 1)) 0) (values (hashtable-ref h \"strasse\" #f) (flsqrt 4.0) (string-titlecase \"who's there?\"))");
    fixture.execute(
        0,
        "",
        "",
        "2\n2.0\n\"Who's There?\"\n",
        &["$file:unicode-table.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_05() {
    let fixture = Packaged::new();
    fixture.source("counter.sls", "(library (counter (1)) (export next!) (import (rnrs)) (define h (make-eq-hashtable)) (define-syntax next! (syntax-rules () ((_ key) (begin (hashtable-update! h key (lambda (n) (+ n 1)) 0) (hashtable-ref h key 0))))))");
    fixture.source(
        "counter.ss",
        "(import (rnrs) (counter (1))) (list (next! 'a) (next! 'a) (next! 'b))",
    );
    fixture.execute(
        0,
        "",
        "",
        "(1 2 1)\n",
        &["--library", "$file:counter.sls", "$file:counter.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_06() {
    let fixture = Packaged::new();
    fixture.source("helper.sls", "(library (helper) (export next) (import (rnrs)) (define n 40) (define (next) (set! n (+ n 1)) n))");
    fixture.source("macros.sls", "(library (macros) (export a b) (import (rnrs) (for (helper) expand)) (define hidden 99) (define-syntax a (lambda (stx) (with-syntax ((n (datum->syntax #'a (next)))) #'(list n hidden)))) (define-syntax b (lambda (stx) (datum->syntax #'b (next)))))");
    fixture.source("phases.ss", "(import (rnrs) (rnrs eval) (macros)) (define e (environment '(rnrs) '(macros))) (write (list (a) (b))) (newline) (write (eval '(a) e)) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "((41 99) 42)\n(43 99)\n",
        &[
            "--library",
            "$file:helper.sls",
            "--library",
            "$file:macros.sls",
            "$file:phases.ss",
        ],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_07() {
    let fixture = Packaged::new();
    fixture.source(
        "shared.sls",
        "(library (shared) (export box) (import (rnrs)) (define box (vector #f)))",
    );
    fixture.source("inner.sls", "(library (inner) (export inner) (import (rnrs) (for (shared) expand)) (define-syntax inner (lambda (stx) ((vector-ref box 0) #'42))))");
    fixture.source("nested.ss", "(import (rnrs) (for (rnrs eval) expand) (for (shared) expand)) (define-syntax outer (lambda (stx) (call/cc (lambda (leave) (vector-set! box 0 leave) (eval '(inner) (environment '(rnrs) '(inner))) #'0)))) (outer)");
    fixture.execute(
        0,
        "",
        "",
        "42\n",
        &[
            "--library",
            "$file:shared.sls",
            "--library",
            "$file:inner.sls",
            "$file:nested.ss",
        ],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_08() {
    let fixture = Packaged::new();
    fixture.source("spliced.sls", "(library (spliced) (export answer get retained) (import (rnrs)) (let-syntax ((def (syntax-rules () ((_ name value) (define name value)))) (defmacro (syntax-rules () ((_ name value) (define-syntax name (syntax-rules () ((_) value))))))) (def answer 42) (defmacro get 43)) (let-syntax ((private (syntax-rules () ((_) 44)))) (define-syntax retained (syntax-rules () ((_) (private))))))");
    fixture.source("spliced.ss", "(import (rnrs) (rnrs eval) (spliced)) (define env (environment '(rnrs) '(spliced))) (list answer (get) (retained) (eval '(list answer (get) (retained)) env) (eval '(let () (let-syntax ((def (syntax-rules () ((_ n v) (define n v))))) (def n 45)) n) env))");
    fixture.execute(
        0,
        "",
        "",
        "(42 43 44 (42 43 44) 45)\n",
        &["--library", "$file:spliced.sls", "$file:spliced.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_09() {
    let fixture = Packaged::new();
    fixture.source("callback.ss", "(import (rnrs)) (define h (make-eq-hashtable)) (define saved #f) (define phase 0) (let ((answer (guard (c ((assertion-violation? c) 'rejected)) (hashtable-update! h 'a (lambda (n) (call/cc (lambda (k) (set! saved k) 7))) 0) 'written))) (if (= phase 0) (begin (set! phase 1) (saved 99)) (list answer (hashtable-ref h 'a #f))))");
    fixture.execute(
        0,
        "",
        "",
        "(rejected 7)\n",
        &["$file:callback.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_10() {
    let fixture = Packaged::new();
    fixture.source("malformed.ss", "(import (rnrs)) (list 1");
    fixture.source("missing.ss", "(import (does not exist))");
    fixture.execute(1, "", "", "", &["$file:malformed.ss"], &[], &[]);
    fixture.execute(1, "", "", "", &["$file:missing.ss"], &[], &[]);
}
#[test]
fn java_packaged_11() {
    let fixture = Packaged::new();
    fixture.source("log-zero-handled.ss", "(import (rnrs)) (write (list (guard (c ((assertion-violation? c) #t) (else #f)) (log 0 1+i) #f) (eqv? (log 0.0) -inf.0))) (newline)");
    fixture.source("log-zero-unhandled.ss", "(import (rnrs)) (log 1+i 0)");
    fixture.execute(
        0,
        "",
        "",
        "(#t #t)\n",
        &["$file:log-zero-handled.ss"],
        &[],
        &[],
    );
    fixture.execute(
        1,
        "",
        "",
        "",
        &["$file:log-zero-unhandled.ss"],
        &["[assertion]"],
        &[],
    );
}
#[test]
fn java_packaged_12() {
    let fixture = Packaged::new();
    fixture.source("zero-expt-handled.ss", "(import (rnrs)) (write (list (= (expt 0 1+i) 0) (= (expt 0.0 1-i) 0.0) (expt 0 0) (guard (c ((implementation-restriction-violation? c) #t) (else #f)) (expt 0 +i) #f))) (newline)");
    fixture.source("zero-expt-unhandled.ss", "(import (rnrs)) (expt 0 -1)");
    fixture.execute(
        0,
        "",
        "",
        "(#t #t 1 #t)\n",
        &["$file:zero-expt-handled.ss"],
        &[],
        &[],
    );
    fixture.execute(
        1,
        "",
        "",
        "",
        &["$file:zero-expt-unhandled.ss"],
        &["[unsupported]"],
        &[],
    );
}
#[test]
fn java_packaged_13() {
    let fixture = Packaged::new();
    fixture.source("exact-expt-range.ss", "(import (rnrs)) (define n (expt 10 400)) (define probe-third (/ 1.0 3.0)) (write (list (< (abs (- (/ (expt (* n n) 1/4) 1e200) 1)) 1e-12) (< (abs (- (expt (/ (+ n 1) n) (/ n 3)) (exp probe-third))) 1e-12) (< (magnitude (- (expt (make-rectangular 1 (/ 1 n)) (/ n 3)) (make-rectangular (cos probe-third) (sin probe-third)))) 1e-12))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "(#t #t #t)\n",
        &["$file:exact-expt-range.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_14() {
    let fixture = Packaged::new();
    fixture.source("axis-expt.ss", "(import (rnrs) (rnrs eval) (rename (only (rnrs base) expt) (expt power))) (define n (expt 10 400)) (define z (power +i (/ n 3))) (define w (power (- (* n n)) (+ 1/2 (/ 1 n)))) (write (list (and (< (abs (+ (real-part z) 0.5)) 1e-12) (< (abs (- (imag-part z) (/ (sqrt 3.0) 2))) 1e-12)) (and (< (abs (+ (real-part w) (angle -1))) 1e-11) (eqv? (imag-part w) +inf.0)) (eval '(< (abs (- (imag-part (expt +i (/ (+ (expt 10 400) 1) 3))) 0.5)) 1e-12) (environment '(rnrs))))) (newline)");
    fixture.execute(0, "", "", "(#t #t #t)\n", &["$file:axis-expt.ss"], &[], &[]);
}
#[test]
fn java_packaged_15() {
    let fixture = Packaged::new();
    fixture.source("budget.ss", "(import (rnrs)) (hashtable-ref (make-hashtable (lambda (key) (let loop () (loop))) eq?) 'key #f)");
    fixture.execute(
        1,
        "",
        "",
        "",
        &["$file:budget.ss"],
        &["Instruction budget exhausted"],
        &[],
    );
}
#[test]
fn java_packaged_16() {
    let fixture = Packaged::new();
    fixture.source("ports.ss", "(import (rnrs)) (define bytes (call-with-bytevector-output-port (lambda (p) (put-datum p '(1+2i \"中文\" #vu8(0 255)))) (make-transcoder (utf-16-codec) (eol-style none)))) (define p (open-bytevector-input-port bytes (make-transcoder (utf-16-codec)))) (list (get-datum p) (eof-object? (get-datum p)))");
    fixture.execute(
        0,
        "",
        "",
        "((1+2i \"中文\" #vu8(0 255)) #t)\n",
        &["$file:ports.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_17() {
    let fixture = Packaged::new();
    fixture.source("dynamic.sls", "(library (dynamic) (export next) (import (rnrs)) (define n 40) (define (next) (set! n (+ n 1)) n))");
    fixture.source("dynamic.ss", "(import (rnrs) (rnrs eval)) (define a (environment '(rnrs) '(dynamic))) (define b (environment '(dynamic))) (list (eval '(next) a) (eval '(next) b))");
    fixture.execute(
        0,
        "",
        "",
        "(41 42)\n",
        &["--library", "$file:dynamic.sls", "$file:dynamic.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_18() {
    let fixture = Packaged::new();
    fixture.source("report.ss", "(import (rnrs) (rnrs eval) (rnrs r5rs)) (list (cdr (command-line)) (eval '(force (delay (+ 40 2))) (scheme-report-environment 5)))");
    fixture.execute(
        0,
        "",
        "",
        "((\"\" \"--flag\" \"中文\") 42)\n",
        &["$file:report.ss", "", "--flag", "中文"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_19() {
    let fixture = Packaged::new();
    fixture.source("files.ss", "(import (rnrs)) (with-output-to-file \"data.txt\" (lambda () (write '(\"中文\" 1+2i)) (newline))) (let ((result (with-input-from-file \"data.txt\" (lambda () (list (read) (eof-object? (read))))))) (list result (guard (c ((i/o-file-already-exists-error? c) 'protected)) (open-output-file \"data.txt\")) (begin (delete-file \"data.txt\") (file-exists? \"data.txt\"))))");
    fixture.execute(
        0,
        "",
        "",
        "(((\"中文\" 1+2i) #t) protected #f)\n",
        &["$file:files.ss"],
        &[],
        &["data.txt"],
    );
}
#[test]
fn java_packaged_20() {
    let fixture = Packaged::new();
    fixture.source("streams.ss", "(import (rnrs)) (display \"warn\" (current-error-port)) (put-u8 (standard-output-port) 65) (list (get-line (current-input-port)) (read) (eof-object? (read)))");
    fixture.execute(
        0,
        "中文\n9",
        "warn",
        "A(\"中文\" 9 #t)\n",
        &["$file:streams.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_21() {
    let fixture = Packaged::new();
    fixture.source("property.sls", "(library (property) (export view) (import (rnrs)) (define state (vector 1)) (define-syntax view (identifier-syntax (_ (vector-ref state 0)) ((set! _ e) (vector-set! state 0 e)))))");
    fixture.source("property.ss", "(import (rnrs) (rnrs eval) (rename (property) (view v))) (define env (environment '(rnrs) '(property))) (set! v 7) (list v (eval '(set! view 8) env) (eval 'view env) v)");
    fixture.execute(
        0,
        "",
        "",
        "(7 #<unspecified> 8 8)\n",
        &["--library", "$file:property.sls", "$file:property.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_22() {
    let fixture = Packaged::new();
    fixture.source("custom.sls", "(library (custom) (export connect) (import (rnrs)) (define (connect bytes) (let ((source (open-bytevector-input-port bytes))) (transcoded-port (make-custom-binary-input-port \"fixture\" (lambda (buffer start count) (let ((n (get-bytevector-n! source buffer start count))) (if (eof-object? n) 0 n))) #f #f #f) (make-transcoder (utf-16-codec))))))");
    fixture.source("custom.ss", "(import (rnrs) (rnrs eval) (custom)) (define p (connect (string->bytevector \"(1 \\\"中文\\\")\\r\\n\" (make-transcoder (utf-16-codec) (eol-style none))))) (list (get-datum p) (get-char p) (port-eof? p) (eval '(let ((p (make-custom-textual-input-port \"eof\" (lambda args 0) #f #f #f))) (port-eof? p)) (environment '(rnrs))))");
    fixture.execute(
        0,
        "",
        "",
        "((1 \"中文\") #\\xa #t #t)\n",
        &["--library", "$file:custom.sls", "$file:custom.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_23() {
    let fixture = Packaged::new();
    fixture.source("procedural.sls", "(library (procedural) (export next get) (import (for (rnrs) run expand)) (define secret 42) (define-syntax get (lambda (s) #'secret)) (define-syntax next (let ((n 0)) (lambda (s) (set! n (+ n 1)) (syntax-case s () ((k) (datum->syntax #'k n)))))))");
    fixture.source("procedural.ss", "(import (rnrs) (rnrs eval) (procedural)) (define env (environment '(rnrs) '(procedural))) (list (get) (next) (eval '(next) env) (eval '(next) env) (with-syntax (((x ...) #'(a b))) (syntax->datum #`#(start x ... #,@(list #'end)))))");
    fixture.execute(
        0,
        "",
        "",
        "(42 1 2 3 #(start a b end))\n",
        &["--library", "$file:procedural.sls", "$file:procedural.ss"],
        &[],
        &[],
    );
}
