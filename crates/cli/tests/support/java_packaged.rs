// 从冻结 Java AST 生成；未知语句保留未迁移，禁止手工删除失败用例。
use super::Packaged;
#[test]
fn java_packaged_00() {
    let fixture = Packaged::new();
    fixture.source("retained.sls", "(library (retained inputs) (export m) (import (rnrs)) (define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #'(let ((old 42)) id)) (begin (set! saved #'id) #'0))))))))");
    fixture.source("retained.ss", "(import (rnrs) (rnrs eval) (retained inputs)) (m x) (write (eval '(m x) (environment '(rnrs) '(retained inputs)))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "42\n",
        &["--library", "$file:retained.sls", "$file:retained.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_01() {
    let fixture = Packaged::new();
    fixture.source("control.sls", "(library (contract control) (export escape-before) (import (rnrs)) (define (escape-before value) (call/cc (lambda (escape) (dynamic-wind (lambda () (escape value)) #f #f)))))");
    fixture.source("control.ss", "(import (rnrs) (rnrs eval) (rename (contract control) (escape-before first))) (write (list (first 42) (eval '(first 43) (environment '(rnrs) '(rename (contract control) (escape-before first)))) (guard (c ((syntax-violation? c) #t)) (eval '(when #t) (environment '(rnrs))) #f) (call-with-values (lambda () (unless #f (values 7 8))) list))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "(42 43 #t (7 8))\n",
        &["--library", "$file:control.sls", "$file:control.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_02() {
    let fixture = Packaged::new();
    fixture.source("objects.sls", "(library (contract objects) (export transform) (import (rnrs)) (define (transform s) (list->vector (map char->integer (string->list (string-foldcase s))))))");
    fixture.source("objects.ss", "(import (rnrs) (rnrs eval) (contract objects)) (write (list (transform \"Stra\\xDF;e\\x1F600;\") (eval '(transform \"\\x130;\") (environment '(rnrs) '(contract objects))) (call-with-values (lambda () (partition even? '(1 2 3 4))) list))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "(#(115 116 114 97 115 115 101 128512) #(105 775) ((2 4) (1 3)))\n",
        &["--library", "$file:objects.sls", "$file:objects.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_03() {
    let fixture = Packaged::new();
    fixture.source("port-contract.sls", "(library (contract port) (export rejected) (import (rnrs)) (define (rejected thunk) (guard (c ((assertion-violation? c) #t) (else #f)) (thunk) #f)))");
    fixture.source("port-contract.ss", "(import (rnrs) (rnrs eval) (contract port)) (write (list (let-values (((p extract) (open-bytevector-output-port))) (and (rejected (lambda () (put-u8 p (expt 2 100)))) (zero? (bytevector-length (extract))))) (eval '(let ((p (open-string-input-port \"A\")) (b (make-string 1))) (and (rejected (lambda () (get-string-n! p b 0 (expt 2 100)))) (char=? (get-char p) #\\A))) (environment '(rnrs) '(contract port))))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "(#t #t)\n",
        &[
            "--library",
            "$file:port-contract.sls",
            "$file:port-contract.ss",
        ],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_04() {
    let fixture = Packaged::new();
    fixture.source("rationalize.sls", "(library (contract rationalize) (export simplify) (import (rnrs)) (define (simplify x t) (rationalize x t)))");
    fixture.source("rationalize.ss", "(import (rnrs) (rnrs eval) (contract rationalize)) (define h (expt 10 1000)) (write (list (simplify h +inf.0) (simplify +inf.0 h) (eval '(simplify (- (expt 10 1000)) -inf.0) (environment '(rnrs) '(contract rationalize))) (call-with-values (lambda () (div0-and-mod0 3 2)) list) (eval '(< 0.9e100 (* (expt 10 400) 1e-300) 1.1e100) (environment '(rnrs))) (= (+ +inf.0 (- h)) +inf.0))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "(0.0 +inf.0 0.0 (2 -1) #t #t)\n",
        &["--library", "$file:rationalize.sls", "$file:rationalize.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_05() {
    let fixture = Packaged::new();
    fixture.source("bits.sls", "(library (contract bits) (export inspect) (import (rnrs)) (define (inspect n index) (list (bitwise-bit-set? n index) (bitwise-copy-bit n index (if (< n 0) 1 0)) (bitwise-bit-field n index (+ index 1)) (bitwise-reverse-bit-field n index index))))");
    fixture.source("bits.ss", "(import (rnrs) (rnrs eval) (contract bits)) (define huge (expt 2 100)) (write (list (inspect 42 huge) (inspect -42 huge) (bitwise-rotate-bit-field 1 0 8 (+ huge 1)) (eval '(inspect -42 (expt 2 100)) (environment '(rnrs) '(contract bits))))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "((#f 42 0 42) (#t -42 1 -42) 2 (#t -42 1 -42))\n",
        &["--library", "$file:bits.sls", "$file:bits.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_06() {
    let fixture = Packaged::new();
    fixture.source("transcoder.sls", "(library (transcoder contract) (export decode) (import (rnrs)) (define (decode b) (map char->integer (string->list (bytevector->string b (make-transcoder (utf-16-codec) (eol-style none)))))))");
    fixture.source("transcoder.ss", "(import (rnrs) (rnrs eval) (transcoder contract)) (write (list (decode #vu8(254 255 254 255 0 65)) (eval '(decode #vu8(255 254 255 254 65 0)) (environment '(rnrs) '(transcoder contract))) (let* ((raw (open-bytevector-input-port #vu8(254 255 254 255 0 65))) (p (transcoded-port (make-custom-binary-input-port \"one-byte\" (lambda (b start count) (let ((n (get-bytevector-n! raw b start (min count 1)))) (if (eof-object? n) 0 n))) #f #f #f) (make-transcoder (utf-16-codec) (eol-style none))))) (map char->integer (string->list (get-string-all p)))))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "((65279 65) (65279 65) (65279 65))\n",
        &["--library", "$file:transcoder.sls", "$file:transcoder.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_07() {
    let fixture = Packaged::new();
    fixture.source("bytevector-flags.sls", "(library (bytevector flags) (export decode) (import (rnrs)) (define (decode flag) (map char->integer (string->list (utf16->string #vu8(254 255 0 65) (endianness big) flag)))))");
    fixture.source("bytevector-flags.ss", "(import (rnrs) (rnrs eval) (bytevector flags)) (write (list (decode 'mandatory) (decode #f) (eval '(map char->integer (string->list (utf32->string #vu8(0 0 254 255 0 0 0 65) (endianness big) '()))) (environment '(rnrs))))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "((65279 65) (65) (65279 65))\n",
        &[
            "--library",
            "$file:bytevector-flags.sls",
            "$file:bytevector-flags.ss",
        ],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_08() {
    let fixture = Packaged::new();
    fixture.source("invocation-helper.sls", "(library (invocation helper) (export value) (import (rnrs)) (define value (raise-continuable 'need)))");
    fixture.source("invocation-macros.sls", "(library (invocation macros) (export result) (import (rnrs) (invocation helper)) (define-syntax result (syntax-rules () ((_) value))))");
    fixture.source("invocation.ss", "(import (rnrs) (rnrs eval)) (write (with-exception-handler (lambda (x) (if (eq? x 'need) 42 (raise x))) (lambda () (let ((e (environment '(rnrs) '(for (invocation macros) expand)))) (list (eval '(result) e) (eval '(result) e)))))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "(42 42)\n",
        &[
            "--library",
            "$file:invocation-helper.sls",
            "--library",
            "$file:invocation-macros.sls",
            "$file:invocation.ss",
        ],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_09() {
    let fixture = Packaged::new();
    fixture.source("mixed-record.sls", "(library (mixed record) (export build) (import (rnrs)) (define-syntax build (syntax-rules () ((_ field) (let () (define-record-type t (fields (mutable field))) (define r (make-t 1)) (t-x-set! r 42) (t-x r))))))");
    fixture.source("mixed-record-use.ss", "(import (rnrs) (rnrs eval) (mixed record)) (write (list (let ((t-x-set! 0)) (build x)) (eval '(build x) (environment '(rnrs) '(mixed record))))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "(42 42)\n",
        &[
            "--library",
            "$file:mixed-record.sls",
            "$file:mixed-record-use.ss",
        ],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_10() {
    let fixture = Packaged::new();
    fixture.source("conditions.sls", "(library (contract condition) (export &custom make-custom custom? custom-x) (import (rnrs)) (define-condition-type &custom &error make-custom custom? (x custom-x)))");
    fixture.source("conditions-use.ss", "(import (rnrs) (rnrs eval) (contract condition)) (define get (condition-accessor (record-type-descriptor &custom) (lambda (c) (raise-continuable (custom-x c))))) (write (list (with-exception-handler (lambda (x) (values x 43)) (lambda () (call-with-values (lambda () (get (condition (make-warning) (make-custom 42)))) list))) (eval '(let ((c (condition (make-custom 44) (make-custom 99)))) (list (custom? c) (custom-x c) (error? c))) (environment '(rnrs) '(contract condition))))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "((42 43) (#t 44 #t))\n",
        &[
            "--library",
            "$file:conditions.sls",
            "$file:conditions-use.ss",
        ],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_11() {
    let fixture = Packaged::new();
    fixture.source("record-maker.sls", "(library (record maker) (export build) (import (rnrs)) (define-syntax build (syntax-rules () ((_ v) (let () (define-record-type t (fields (mutable x))) (define r (make-t v)) (t-x-set! r (+ (t-x r) 1)) (list (t-x r) (t? r)))))))");
    fixture.source("record-use.ss", "(import (rnrs) (rnrs eval) (rename (record maker) (build construct))) (write (list (let ((make-t 0) (t-x 0) (t-x-set! 0) (t? 0)) (construct 41)) (eval '(let ((make-t 0) (t-x 0) (t-x-set! 0) (t? 0)) (build 42)) (environment '(rnrs) '(record maker))))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "((42 #t) (43 #t))\n",
        &["--library", "$file:record-maker.sls", "$file:record-use.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_12() {
    let fixture = Packaged::new();
    fixture.source("record-domains.ss", "(import (rnrs) (rnrs eval)) (define (rejected? expression) (guard (c ((assertion-violation? c) #t)) (eval expression (environment '(rnrs))) #f)) (write (list (rejected? '(let () (define-record-type t (protocol #f)) (make-t))) (rejected? '(let () (define-record-type t (parent-rtd #f #f)) (make-t))) (rejected? '(let () (define-record-type t) (define-record-type u (parent-rtd (record-type-descriptor t) #f)) (make-u)))))(newline)");
    fixture.execute(
        0,
        "",
        "",
        "(#t #f #f)\n",
        &["$file:record-domains.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_13() {
    let fixture = Packaged::new();
    fixture.source("colors-contract.sls", "(library (colors contract) (export colors) (import (rnrs enums)) (define-enumeration color (red green blue) colors))");
    fixture.source("enum-sort-contract.ss", "(import (rnrs) (rnrs eval) (colors contract) (prefix (colors contract) c:)) (define e (environment '(rnrs) '(colors contract))) (write (list (enum-set->list (enum-set-union (colors red) (c:colors blue))) (eval '(enum-set->list (colors blue red blue)) e) (eval '(list-sort (lambda (x y) (< (car x) (car y))) '((2 a) (1 b) (2 c) (1 d))) e) (guard (c ((assertion-violation? c) #t)) (enum-set-union (colors red) (make-enumeration '(red green blue))) #f))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "((red blue) (red blue) ((1 b) (1 d) (2 a) (2 c)) #t)\n",
        &[
            "--library",
            "$file:colors-contract.sls",
            "$file:enum-sort-contract.ss",
        ],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_14() {
    let fixture = Packaged::new();
    fixture.source("list-prefix.ss", "(import (rnrs) (rnrs eval)) (write (list (for-all even? '(3 1 . bad)) (find even? '(1 4 . bad)) (memp even? '(1 4 . bad)) (assp even? '((1 . a) (2 . b) . bad)) (eval '(exists even? '(1 2 . bad)) (environment '(rnrs))))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "(#f 4 (4 . bad) (2 . b) #t)\n",
        &["$file:list-prefix.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_15() {
    let fixture = Packaged::new();
    fixture.source("eval-condition.ss", "(import (rnrs) (rnrs eval)) (define env (environment '(rnrs))) (define (check form) (guard (c (else (list (assertion-violation? c) (syntax-violation? c)))) (eval form env))) (write (list (check '(set! + 2)) (check '(lambda () (set! + 2))) (check '(define x 1)) (check '(let ((+ 1)) (set! + 42) +)) (check '(+ 40 2)))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "((#f #t) (#f #t) (#f #t) 42 42)\n",
        &["$file:eval-condition.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_16() {
    let fixture = Packaged::new();
    fixture.source("binding-maker.sls", "(library (binding maker) (export build) (import (rnrs)) (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((outer #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p outer) (q #'x)) #'(let ((p 40)) (set! q 42) q))))))))");
    fixture.source("binding-use.ss", "(import (rnrs) (rnrs eval) (binding maker)) (write (list (build) (eval '(build) (environment '(rnrs) '(binding maker))))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "(42 42)\n",
        &[
            "--library",
            "$file:binding-maker.sls",
            "$file:binding-use.ss",
        ],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_17() {
    let fixture = Packaged::new();
    fixture.source("pattern-identity.ss", "(import (rnrs) (rnrs eval)) (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((a #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p a) (q #'x)) #'(list (syntax-case '42 () (p (syntax->datum #'q))) (let-syntax ((test (syntax-rules () ((_ p) q)))) (test 43))))))))) (write (build)) (newline) (write (guard (c ((syntax-violation? c) 'rejected)) (eval '(let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((a #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p a) (q #'x)) #'(syntax-case '(1 2) () ((p q) 'wrong)))))))) (build)) (environment '(rnrs))))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "(42 43)\nrejected\n",
        &["$file:pattern-identity.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_18() {
    let fixture = Packaged::new();
    fixture.source(
        "unused-template.ss",
        "(import (rnrs)) (display 'wrong) (define-syntax m (syntax-rules () ((_ (x ...)) x)))",
    );
    fixture.source("template-eval.ss", "(import (rnrs) (rnrs eval)) (write (guard (c ((syntax-violation? c) #t) (else #f)) (eval '(let () (define-syntax m (syntax-rules () ((_ (x ...)) '(x ... ...)))) (m ())) (environment '(rnrs))) #f)) (newline)");
    fixture.execute(
        1,
        "",
        "",
        "",
        &["$file:unused-template.ss"],
        &["[syntax]"],
        &[],
    );
    fixture.execute(0, "", "", "#t\n", &["$file:template-eval.ss"], &[], &[]);
}
#[test]
fn java_packaged_19() {
    let fixture = Packaged::new();
    fixture.source("literal-marks.sls", "(library (literal marks) (export make) (import (rnrs)) (define x 1) (define-syntax make (syntax-rules () ((_ p) (let-syntax ((m (syntax-rules (x x) ((_ p) 'variable) ((_ x) 'literal)))) (list (m 9) (m x)))))))");
    fixture.source("literal-marks.ss", "(import (rnrs) (rnrs eval) (literal marks)) (write (let ((x 2)) (make x))) (newline) (write (eval '(syntax-case #'tag (tag tag) (tag 'ok)) (environment '(rnrs)))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "(variable variable)\nok\n",
        &[
            "--library",
            "$file:literal-marks.sls",
            "$file:literal-marks.ss",
        ],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_20() {
    let fixture = Packaged::new();
    fixture.source("titlecase-words.ss", "(import (rnrs) (rnrs eval)) (write (map string-titlecase '(\"a:A\" \"a::A\" \"a\\xFE55;A\" \"a\\xFF1A;A\"))) (newline) (write (eval '(string-titlecase \"a:\\x308;A\") (environment '(rnrs)))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "(\"A:a\" \"A::A\" \"A﹕a\" \"A：a\")\n\"A:̈a\"\n",
        &["$file:titlecase-words.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_21() {
    let fixture = Packaged::new();
    fixture.source("titlecase-combining.ss", "(import (rnrs) (rnrs eval)) (write (map char->integer (string->list (string-titlecase \"\\x345;A\")))) (newline) (write (eval '(map char->integer (string->list (string-titlecase \"a \\x345;B\"))) (environment '(rnrs)))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "(921 65)\n(65 32 921 66)\n",
        &["$file:titlecase-combining.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_22() {
    let fixture = Packaged::new();
    fixture.source("binding-eval.ss", "(import (rnrs) (rnrs eval)) (write (guard (c ((syntax-violation? c) #t) (else #f)) (eval '(let () (define define 17) (list define)) (environment '(rnrs))) #f)) (newline)");
    fixture.source(
        "binding-invalid.ss",
        "(import (rnrs)) (let () (define-syntax foo (lambda (e) (+ 1 2))) (define + 2) (foo))",
    );
    fixture.execute(0, "", "", "#t\n", &["$file:binding-eval.ss"], &[], &[]);
    fixture.execute(
        1,
        "",
        "",
        "",
        &["$file:binding-invalid.ss"],
        &["[syntax]"],
        &[],
    );
}
#[test]
fn java_packaged_23() {
    let fixture = Packaged::new();
    fixture.source("body.sls", "(library (body-region) (export run shadow) (import (rnrs)) (define (run x) (define x 42) x) (define-syntax shadow (syntax-rules () ((_ name) (define name 43)))))");
    fixture.source("body.ss", "(import (rnrs) (rnrs eval) (body-region)) (write (list (run 1) (let ((x 2)) (shadow x) x) (eval '(letrec* ((x 3)) (define x 44) x) (environment '(rnrs))))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "(42 43 44)\n",
        &["--library", "$file:body.sls", "$file:body.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_24() {
    let fixture = Packaged::new();
    fixture.source("minmax.ss", "(import (rnrs) (rnrs eval)) (write (list (guard (c ((assertion-violation? c) #t) (else #f)) (min +nan.0 #f) #f) (guard (c ((assertion-violation? c) #t) (else #f)) (eval '(max 1 +nan.0 'bad) (environment '(rnrs))) #f) (nan? (max 1 +nan.0 2)))) (newline)");
    fixture.execute(0, "", "", "(#t #t #t)\n", &["$file:minmax.ss"], &[], &[]);
}
#[test]
fn java_packaged_25() {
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
fn java_packaged_26() {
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
fn java_packaged_27() {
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
fn java_packaged_28() {
    let fixture = Packaged::new();
    fixture.source("top-def.sls", "(library (top def) (export def) (import (rnrs)) (define-syntax def (syntax-rules () ((_ name value) (define name value)))))");
    fixture.source("interleaved.ss", "(import (rnrs) (top def)) (define (get) later) (display 'start) (def later 42) (write (get)) (define-syntax answer (syntax-rules () ((_) 43))) (write (answer)) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "start4243\n",
        &["--library", "$file:top-def.sls", "$file:interleaved.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_29() {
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
fn java_packaged_30() {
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
fn java_packaged_31() {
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
fn java_packaged_32() {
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
fn java_packaged_33() {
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
fn java_packaged_34() {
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
fn java_packaged_35() {
    let fixture = Packaged::new();
    fixture.source("malformed.ss", "(import (rnrs)) (list 1");
    fixture.source("missing.ss", "(import (does not exist))");
    fixture.execute(1, "", "", "", &["$file:malformed.ss"], &[], &[]);
    fixture.execute(1, "", "", "", &["$file:missing.ss"], &[], &[]);
}
#[test]
fn java_packaged_36() {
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
fn java_packaged_37() {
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
fn java_packaged_38() {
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
fn java_packaged_39() {
    let fixture = Packaged::new();
    fixture.source("axis-expt.ss", "(import (rnrs) (rnrs eval) (rename (only (rnrs base) expt) (expt power))) (define n (expt 10 400)) (define z (power +i (/ n 3))) (define w (power (- (* n n)) (+ 1/2 (/ 1 n)))) (write (list (and (< (abs (+ (real-part z) 0.5)) 1e-12) (< (abs (- (imag-part z) (/ (sqrt 3.0) 2))) 1e-12)) (and (< (abs (+ (real-part w) (angle -1))) 1e-11) (eqv? (imag-part w) +inf.0)) (eval '(< (abs (- (imag-part (expt +i (/ (+ (expt 10 400) 1) 3))) 0.5)) 1e-12) (environment '(rnrs))))) (newline)");
    fixture.execute(0, "", "", "(#t #t #t)\n", &["$file:axis-expt.ss"], &[], &[]);
}
#[test]
fn java_packaged_40() {
    let fixture = Packaged::new();
    fixture.source("identities.sls", "(library (a b) (export n) (import (rnrs)) (define n 11)) (library (a\\x20;b) (export n n (rename (n value) (n value))) (import (rnrs)) (define n 42))");
    fixture.source("identities.ss", "(import (rnrs) (prefix (a b) x:) (prefix (a\\x20;b) y:) (prefix (only (rnrs base) + +) a:) (prefix (except (only (rnrs base) + -) - -) b:) (rename (only (rnrs base) if) (if choose) (if branch))) (write (list x:n y:n (eq? y:n y:value) (a:+ 20 22) (b:+ 40 2) (choose #t 1 (error #f \"wrong branch\")) (branch #f (error #f \"wrong branch\") 2))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "(11 42 #t 42 42 1 2)\n",
        &["--library", "$file:identities.sls", "$file:identities.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_41() {
    let fixture = Packaged::new();
    fixture.source("budget.ss", "(import (rnrs)) (hashtable-ref (make-hashtable (lambda (key) (let loop () (loop))) eq?) 'key #f)");
    fixture.execute(
        1,
        "",
        "",
        "",
        &["--instruction-budget", "10000", "$file:budget.ss"],
        &["Instruction budget exhausted"],
        &[],
    );
}
#[test]
fn java_packaged_42() {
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
fn java_packaged_43() {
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
fn java_packaged_44() {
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
fn java_packaged_45() {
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
fn java_packaged_46() {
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
fn java_packaged_47() {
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
fn java_packaged_48() {
    let fixture = Packaged::new();
    fixture.source("names.sls", "(library (names) (export view) (import (rnrs)) (define-syntax view (identifier-syntax (id 'id) ((set! target (value)) (list 'target value)))))");
    fixture.source("names.ss", "(import (rnrs) (rnrs eval) (rename (names) (view alias))) (define-syntax items (let () (identifier-syntax (_ #f) ((set! target #(x ... tail)) (list 'target x ... tail))))) (define e (environment '(rnrs) '(rename (names) (view alias)))) (write (list alias (set! alias (42)) (set! items #(1 2 3)) (eval 'alias e) (eval '(set! alias (9)) e))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "(alias (alias 42) (items 1 2 3) alias (alias 9))\n",
        &["--library", "$file:names.sls", "$file:names.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_49() {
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
fn java_packaged_50() {
    let fixture = Packaged::new();
    fixture.source("r5rs-range.ss", "(import (rnrs) (rnrs r5rs) (rnrs eval)) (define (restricted thunk) (guard (c ((implementation-restriction-violation? c) 'restricted)) (thunk) 'unexpected)) (write (list (restricted (lambda () (quotient (expt 10 400) 1.0))) (restricted (lambda () (eval '(modulo -1.0 (expt 10 400)) (scheme-report-environment 5)))) (eval '(let ((p (list 1)) (s (make-string 1))) (set-car! p 42) (string-fill! s #\\x1F600) (list (car p) (char->integer (string-ref s 0)))) (scheme-report-environment 5)) (let ((x 42)) (force (delay x))))) (newline)");
    fixture.execute(
        0,
        "",
        "",
        "(restricted restricted (42 128512) 42)\n",
        &["$file:r5rs-range.ss"],
        &[],
        &[],
    );
}
#[test]
fn java_packaged_51() {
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
