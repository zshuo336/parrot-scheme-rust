package parrot.lang.scheme;

import java.nio.charset.StandardCharsets;

public final class CompilerNestingProbe {
    public static void main(String[] args) {
        String[][] wrappers = {
            {"begin", "(begin %s)"},
            {"if", "(if #t %s 0)"},
            {"lambda", "((lambda () %s))"},
            {"let", "(let () %s)"},
            {"let*", "(let* () %s)"},
            {"letrec", "(letrec () %s)"},
            {"letrec*", "(letrec* () %s)"},
            {"let-values", "(let-values () %s)"},
            {"let*-values", "(let*-values () %s)"},
            {"cond", "(cond (#t %s))"},
            {"case", "(case 1 ((1) %s))"},
            {"when", "(when #t %s)"},
            {"unless", "(unless #f %s)"},
            {"do", "(do () (#t %s))"},
            {"guard", "(guard (c (else 0)) %s)"}
        };
        int[] counts = {1, 20, 31, 32, 33, 34, 40, 41, 42, 43, 50, 51, 52, 60, 62, 63, 64,
            65, 80, 83, 84, 85, 86, 100, 120, 125, 127, 128, 129};
        for (String[] wrapper : wrappers) {
            StringBuilder results = new StringBuilder();
            try (Engine engine = new Engine()) {
                for (int count : counts) {
                    String source = "42";
                    for (int i = 0; i < count; i++) source = String.format(wrapper[1], source);
                    String result;
                    try { result = engine.evaluate("nesting.ss", "(import (rnrs)) " + source).value.toString(); }
                    catch (Source.Error error) { result = error.code; }
                    if (results.length() != 0) results.append(',');
                    results.append(count).append('=').append(result);
                    if (!engine.evaluate("recovery.ss", "42").value.toString().equals("42"))
                        throw new AssertionError("Cannot recover after " + wrapper[0] + ":" + count);
                }
            }
            StringBuilder hex = new StringBuilder();
            for (byte octet : results.toString().getBytes(StandardCharsets.UTF_8)) {
                hex.append(Character.forDigit((octet >>> 4) & 15, 16));
                hex.append(Character.forDigit(octet & 15, 16));
            }
            System.out.println("OBS\t" + wrapper[0] + "\t" + hex);
        }
    }
}
