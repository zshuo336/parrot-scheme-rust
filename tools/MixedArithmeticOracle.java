import java.math.BigDecimal;
import java.math.BigInteger;
import java.math.MathContext;
import java.math.RoundingMode;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Random;

/** 仅使用JDK十进制高精度算术，固定原测试全部180个随机样本。 */
public final class MixedArithmeticOracle {
    public static void main(String[] args) throws Exception {
        if (!Path.of("").toAbsolutePath().equals(Path.of(System.getProperty("user.home"), "parrot", "lang", "scheme")))
            throw new IllegalStateException("仅允许在指定远端生成语料");
        Random random = new Random(898254);
        MathContext precision = new MathContext(1800, RoundingMode.HALF_EVEN);
        StringBuilder output = new StringBuilder("# seed=898254 samples=180 precision=1800 rounding=HALF_EVEN\n");
        for (int i = 0; i < 180; i++) {
            BigInteger n = new BigInteger(300, random).add(BigInteger.ONE);
            BigInteger d = new BigInteger(300, random).add(BigInteger.ONE);
            int shift = random.nextInt(2801) - 1400;
            if (shift >= 0) n = n.shiftLeft(shift); else d = d.shiftLeft(-shift);
            if (random.nextBoolean()) n = n.negate();
            double floating = Math.scalb(0.5 + random.nextDouble() / 2, random.nextInt(2001) - 1000);
            if (random.nextBoolean()) floating = -floating;
            BigDecimal a = new BigDecimal(n).divide(new BigDecimal(d), precision);
            BigDecimal b = new BigDecimal(floating);
            output.append(n).append('\t').append(d).append('\t')
                .append(Long.toHexString(Double.doubleToRawLongBits(floating)));
            for (char op : new char[]{'+', '-', '*', '/'}) {
                for (int reverse = 0; reverse < 2; reverse++) {
                    BigDecimal x = reverse == 0 ? a : b, y = reverse == 0 ? b : a;
                    BigDecimal expected = op == '+' ? x.add(y, precision) : op == '-' ? x.subtract(y, precision)
                        : op == '*' ? x.multiply(y, precision) : x.divide(y, precision);
                    output.append('\t').append(Long.toHexString(Double.doubleToRawLongBits(expected.doubleValue())));
                }
            }
            output.append('\n');
        }
        Files.writeString(Path.of(args[0]), output, StandardCharsets.UTF_8);
    }
}
