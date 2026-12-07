import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.Set;
import parrot.lang.scheme.platform.HostRegistry;
import parrot.lang.scheme.platform.UiLeaseCoordinator;

public final class HostIdentityProbe {
    public static void main(String[] args) throws Exception {
        BufferedReader input = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
        for (String line; (line = input.readLine()) != null;) {
            String[] fields = line.split("\\t");
            String text = new String(Character.toChars(Integer.parseInt(fields[2], 16))).repeat(Integer.parseInt(fields[3]));
            boolean accepted;
            try {
                var id = new UiLeaseCoordinator.Identity(fields[1].equals("task") ? text : "task",
                    fields[1].equals("attempt") ? text : "attempt", "engine", Long.parseLong(fields[4]));
                new HostRegistry.Authority(id, fields[1].equals("trace") ? text : "trace",
                    Set.of(), 1, Duration.ofSeconds(1), () -> 0L);
                accepted = true;
            } catch (IllegalArgumentException rejected) {
                accepted = false;
            }
            System.out.println(fields[0] + "\t" + accepted);
        }
    }
}
