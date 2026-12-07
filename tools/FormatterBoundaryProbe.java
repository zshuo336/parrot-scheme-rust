package parrot.lang.scheme.cli;

public final class FormatterBoundaryProbe {
    private static void unchanged(String name, String source) {
        if (!SchemeFormatter.format(name, source).equals(source))
            throw new AssertionError(name + " was changed");
    }

    private static void rejected(String name, String source) {
        try {
            SchemeFormatter.format(name, source);
            throw new AssertionError(name + " was accepted");
        } catch (parrot.lang.scheme.Source.Error error) {
            if (!error.code.equals("restriction") || !error.getMessage().contains("Source exceeds byte limit"))
                throw error;
        }
    }

    public static void main(String[] args) {
        rejected("whitespace.ss", " ".repeat(1_048_577));
        rejected("chinese.ss", ";" + "\u4e2d".repeat(400_000) + "\n");
        System.out.println("PASS\tintrinsic-source-boundary");
        String supplementary = ";" + new String(Character.toChars(0x1f600)).repeat(262_143) + "ab\n";
        unchanged("supplementary.ss", supplementary);
        rejected("supplementary-over.ss", supplementary + ";");
        System.out.println("PASS\tsupplementary-byte-boundary");
        String expanded = "(list\n".repeat(64) + (";" + "\u4e2d".repeat(64) + "\n").repeat(5_000) + ")".repeat(64);
        rejected("expanded.ss", expanded);
        System.out.println("PASS\texpanded-output-reparse");
    }
}
