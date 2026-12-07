package parrot.lang.scheme;

import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.util.List;

/** 对照公开结构和有界预览，不调用用户访问器或修改值。 */
public final class InspectorBoundaryProbe {
    private static void observation(String name, String text) {
        StringBuilder hex=new StringBuilder();
        for(byte octet:text.getBytes(StandardCharsets.UTF_8)) {
            hex.append(Character.forDigit((octet>>>4)&15,16));
            hex.append(Character.forDigit(octet&15,16));
        }
        System.out.println("OBS\t"+name+"\t"+hex);
    }
    private static void preview(String name, Value value) {
        String text=Debugger.render(value);
        if(text.length()>512)throw new AssertionError("Unbounded preview");
        observation(name,text);
    }
    private static void evaluatedPreview(Engine.Interaction session,String name,String source) {
        preview(name,session.evaluate(name+".ss",source).value);
    }
    public static void main(String[] args) {
        preview("scalar-string",new Value.Str("\ud83d\ude00".repeat(130),true));
        preview("scalar-escapes",new Value.Str("\n\r\t\0\u0085\u2028\"\\",true));
        preview("scalar-symbol-128",new Value.Sym("s".repeat(128)));
        preview("scalar-symbol-129",new Value.Sym("s".repeat(129)));
        preview("scalar-symbol-utf16",new Value.Sym("\ud83d\ude00".repeat(65)));
        preview("scalar-positive",new Value.Int(BigInteger.ONE.shiftLeft(1025)));
        preview("scalar-negative-power",new Value.Int(BigInteger.ONE.shiftLeft(1025).negate()));
        preview("scalar-rational",Value.rational(BigInteger.ONE.shiftLeft(1025),BigInteger.valueOf(3)));
        try(Engine engine=new Engine(); Engine.Interaction session=engine.interaction()) {
            evaluatedPreview(session,"graph-list","(list 1 2 3)");
            evaluatedPreview(session,"graph-dotted","(cons 1 2)");
            evaluatedPreview(session,"graph-cycle","(define p (cons 1 '())) (set-cdr! p p) p");
            evaluatedPreview(session,"graph-shared","(vector p p)");
            evaluatedPreview(session,"graph-nodes","(make-vector 200 7)");
            evaluatedPreview(session,"graph-depth","(let loop ((n 20) (v 0)) (if (= n 0) v (loop (- n 1) (vector v))))");
            evaluatedPreview(session,"graph-utf16","(make-vector 3 (make-string 128 #\\x1f600))");
            evaluatedPreview(session,"graph-bytes","(make-bytevector 65 255)");
            evaluatedPreview(session,"graph-complex","1-2i");
            observation("inspect-cycle",session.inspect("p",0));
            session.evaluate("aggregates.ss","(define v (vector p p)) (define wide (make-vector 40 7)) (define deep (let loop ((n 20) (v 0)) (if (= n 0) v (loop (- n 1) (vector v)))))");
            observation("inspect-shared",session.inspect("v",0));
            observation("inspect-width",session.inspect("wide",0));
            observation("inspect-depth",session.inspect("deep",0));
            session.evaluate("objects.ss","(define-record-type (secret make-secret secret?) (opaque #t) (fields value)) (define r (make-secret p)) (define h (make-eq-hashtable)) (hashtable-set! h 'key r) (define port (open-string-input-port \"abc\"))");
            observation("inspect-record",session.inspect("r",0));
            observation("inspect-table",session.inspect("h",0));
            observation("inspect-port",session.inspect("port",0));
            session.evaluate("close.ss","(close-port port)");
            observation("inspect-closed-port",session.inspect("port",0));
            session.evaluate("port-kinds.ss","(define calls 0) (define custom (make-custom-textual-input-port \"inspect\" (lambda (s start count) (set! calls (+ calls 1)) 0) #f #f #f)) (define text (transcoded-port (open-bytevector-input-port #vu8(65)) (native-transcoder))) (define raw (make-custom-binary-input-port \"inspect\" (lambda (s start count) (set! calls (+ calls 1)) 0) #f #f #f)) (define callback (transcoded-port raw (native-transcoder)))");
            observation("inspect-custom-port",session.inspect("custom",0));
            observation("inspect-transcoded-port",session.inspect("text",0));
            observation("inspect-callback-port",session.inspect("callback",0));
            if(!session.evaluate("calls.ss","calls").value.toString().equals("0"))throw new AssertionError("Inspection ran callback");
            session.evaluate("shadow.ss","(define x 99) (define f (lambda (x) (car x)))");
            try { session.evaluate("failure.ss","(f 42)"); } catch(Source.Error expected) {}
            observation("inspect-failed-local",session.inspect("x",0));
            String original=session.snapshot().failure;
            try { session.start("syntax.ss","(if)"); throw new AssertionError("Invalid syntax accepted"); }
            catch(Source.Error expected) {}
            if(!session.snapshot().failure.equals(original))throw new AssertionError("Compile rejection erased diagnostics");
            observation("inspect-retained-local",session.inspect("x",0));
            session.evaluate("success.ss","42");
            observation("inspect-after-success",session.inspect("x",0));
        }
        String library="(library (debug closure) (export f) (import (rnrs)) (define (f x) (+ x 1)))";
        try(Engine engine=new Engine(text->{},java.util.Map.of("debug.sls",library)); Engine.Interaction session=engine.interaction()) {
            session.evaluate("aliases.ss","(import (rename (debug closure) (f alias))) (define captured ((lambda (n) (lambda (x) (+ n x))) 9))");
            String closure=session.inspect("captured",0);
            if(!closure.contains("n = 9"))throw new AssertionError("Capture missing");
            if(session.disassemble("alias").isEmpty())throw new AssertionError("Alias disassembly missing");
            observation("inspect-closure-alias","captured=9;disassembly=present");
        }
        System.out.println("PASS\tinspector-preview-contracts");
    }
}
