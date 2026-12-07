package parrot.lang.scheme;

import java.nio.charset.StandardCharsets;

public final class CompilerDepthProbe {
    public static void main(String[] args) {
        int[] counts = {0, 1, 40, 41, 42, 62, 63, 64, 82, 83, 84, 125, 126, 127, 128, 129};
        for (String kind : new String[]{"let", "let*", "letrec", "letrec*", "let loop", "let-values", "let*-values"}) {
            StringBuilder results = new StringBuilder();
            try (Engine engine = new Engine()) {
                for (int count : counts) {
                    StringBuilder source = new StringBuilder("(import (rnrs)) (").append(kind).append(" (");
                    for (int i = 0; i < count; i++) {
                        if (kind.endsWith("values")) source.append("((x").append(i).append(") (values 0))");
                        else source.append("(x").append(i).append(" 0)");
                    }
                    source.append(") 42)");
                    String result;
                    try { result = engine.evaluate("depth.ss", source.toString()).value.toString(); }
                    catch (Source.Error error) { result = error.code; }
                    if (results.length() != 0) results.append(',');
                    results.append(count).append('=').append(result);
                    if (!engine.evaluate("recovery.ss", "42").value.toString().equals("42"))
                        throw new AssertionError("Cannot recover after " + kind + ":" + count);
                }
            }
            StringBuilder hex = new StringBuilder();
            for (byte octet : results.toString().getBytes(StandardCharsets.UTF_8)) {
                hex.append(Character.forDigit((octet >>> 4) & 15, 16));
                hex.append(Character.forDigit(octet & 15, 16));
            }
            System.out.println("OBS\t" + kind.replace(' ', '_') + "\t" + hex);
        }
        String transformer = "(define-syntax step (let ((n 0)) (lambda (stx) (set! n (+ n 1)) (datum->syntax #'step n))))";
        String[] sources = {
            transformer + " (let* ((a (step)) (b (step))) (list a b (step)))",
            transformer + " (let*-values (((a) (values (step))) ((b) (values (step)))) (list a b (step)))",
            transformer + " (let-values (((a) (values (step))) ((b) (values (step)))) (list a b (step)))",
            "(let* ((x 1) (read (lambda () x)) (x 9)) (list (read) x))",
            "(let*-values (((x . r) (values 1 2 3)) ((read) (values (lambda () (cons x r)))) ((x . r) (values 9 8))) (list (read) x r))",
            "(let ((saved #f) (again #t)) (let* ((x (call/cc (lambda (k) (set! saved k) 1))) (y (+ x 10))) (if again (begin (set! again #f) (saved 2)) (list x y))))"
        };
        String[] expected = {"(3 2 1)", "(1 2 3)", "(1 2 3)", "(1 9)", "((1 2 3) 9 (8))", "(2 12)"};
        for (int i = 0; i < sources.length; i++) {
            try (Engine engine = new Engine()) {
                String actual = engine.evaluate("semantics.ss", "(import (rnrs)) " + sources[i]).value.toString();
                if (!actual.equals(expected[i])) throw new AssertionError(actual + " != " + expected[i]);
            }
        }
        StringBuilder hex = new StringBuilder();
        for (byte octet : String.join(";", expected).getBytes(StandardCharsets.UTF_8)) {
            hex.append(Character.forDigit((octet >>> 4) & 15, 16));
            hex.append(Character.forDigit(octet & 15, 16));
        }
        System.out.println("OBS\tsequential-semantics\t" + hex);
    }
}
