package parrot.lang.scheme.cli;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;

/** 固定JVM的Content-Length边界处理，共1089种两端控制字符组合。 */
public final class JsonBoundaryProbe {
    public static void main(String[] args) throws Exception {
        for (int prefix = 0; prefix <= 32; prefix++) {
            for (int suffix = 0; suffix <= 32; suffix++) {
                String frame = "Content-Length:" + (char) prefix + "2" + (char) suffix + " \r\n\r\n{}";
                if (!JsonIO.read(input(frame)).isJsonObject()) {
                    throw new AssertionError("Boundary mismatch " + prefix + ":" + suffix);
                }
            }
        }
        for (int boundary : new int[] {33, 127}) {
            try {
                JsonIO.read(input("Content-Length:" + (char) boundary + "2\r\n\r\n{}"));
                throw new AssertionError("Invalid boundary accepted");
            } catch (IOException expected) {}
        }
        try {
            JsonIO.read(input("Content-Length:2\r\r\n\r\n{}"));
            throw new AssertionError("Overlapping header separator accepted");
        } catch (IOException expected) {}
        System.out.println("PASS\tascii-trim-boundaries");
    }
    private static ByteArrayInputStream input(String frame) {
        return new ByteArrayInputStream(frame.getBytes(StandardCharsets.US_ASCII));
    }
}
