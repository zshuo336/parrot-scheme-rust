import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.CodingErrorAction;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;

/** 冻结JDK回调流的逐字节UTF8解码预期，包含每个中间前缀和最终终结。 */
public final class HostUtf8Oracle {
    private static void record(MessageDigest digest, StringBuilder output) {
        byte[] bytes = output.toString().getBytes(StandardCharsets.UTF_8);
        digest.update(ByteBuffer.allocate(4).putInt(bytes.length).array());
        digest.update(bytes);
    }
    private static void sample(MessageDigest digest, int... bytes) {
        var decoder = StandardCharsets.UTF_8.newDecoder()
            .onMalformedInput(CodingErrorAction.REPLACE).onUnmappableCharacter(CodingErrorAction.REPLACE);
        ByteBuffer pending = ByteBuffer.allocate(8);
        CharBuffer characters = CharBuffer.allocate(8);
        StringBuilder output = new StringBuilder();
        for (int octet : bytes) {
            pending.put((byte) octet); pending.flip(); characters.clear();
            decoder.decode(pending, characters, false); pending.compact(); characters.flip();
            output.append(characters);
            record(digest, output);
        }
        pending.flip(); characters.clear();
        decoder.decode(pending, characters, true); decoder.flush(characters); characters.flip();
        output.append(characters);
        record(digest, output);
    }
    private static MessageDigest digest() throws Exception { return MessageDigest.getInstance("SHA-256"); }
    private static void result(String name, MessageDigest digest) {
        StringBuilder hex = new StringBuilder();
        for (byte octet : digest.digest()) hex.append(String.format("%02x", octet & 255));
        System.out.println(name + "\t" + hex);
    }
    public static void main(String[] args) throws Exception {
        var single = digest();
        for (int a = 0; a < 256; a++) sample(single, a);
        result("one", single);
        for (int a = 0; a < 256; a++) {
            var pairs = digest();
            for (int b = 0; b < 256; b++) sample(pairs, a, b);
            result("two-" + a, pairs);
        }
        for (int a : new int[]{0xe0, 0xed, 0xef}) {
            var triples = digest();
            for (int b = 0; b < 256; b++) for (int c = 0; c < 256; c++) sample(triples, a, b, c);
            result("three-" + a, triples);
        }
        int[] edges = {0, 0x41, 0x7f, 0x80, 0x9f, 0xa0, 0xbf, 0xc0, 0xff};
        for (int a : new int[]{0xf0, 0xf4}) {
            var quads = digest();
            for (int b = 0; b < 256; b++) for (int c : edges) for (int d : edges) sample(quads, a, b, c, d);
            result("four-" + a, quads);
        }
    }
}
