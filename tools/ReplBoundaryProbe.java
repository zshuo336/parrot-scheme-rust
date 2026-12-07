package parrot.lang.scheme.cli;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;

/** 通过真实Main/REPL入口确认命令、trace及诊断的可观察边界。 */
public final class ReplBoundaryProbe {
    private static final class Result {
        final int status;
        final String out, err;
        Result(int status, String out, String err) {
            this.status = status; this.out = out; this.err = err;
        }
    }
    private static Result run(String input) throws Exception {
        ByteArrayOutputStream out = new ByteArrayOutputStream(), err = new ByteArrayOutputStream();
        int status = Main.run(new String[] {"--no-prompt"},
            new ByteArrayInputStream(input.getBytes(StandardCharsets.UTF_8)),
            new PrintStream(out, true, "UTF-8"), new PrintStream(err, true, "UTF-8"));
        return new Result(status, out.toString("UTF-8"), err.toString("UTF-8"));
    }
    private static void require(boolean ok, Result result) {
        if (!ok) throw new AssertionError("status=" + result.status + " out=" + result.out + " err=" + result.err);
    }
    public static void main(String[] args) throws Exception {
        Result result = run("::quit\n42\n");
        require(result.status == 1 && result.out.equals("42\n") && result.err.contains("未知命令"), result);
        System.out.println("PASS\texact-colon");
        for (int scalar : new int[] {32, 9, 28, 29, 30, 31, 0x1680, 0x2000, 0x2006, 0x2008, 0x205f, 0x3000}) {
            char w = (char) scalar;
            result = run("" + w + ":budget" + w + "2000" + w + "\n:budget\n");
            require(result.status == 0 && result.out.equals("instruction-budget=2000\ninstruction-budget=2000\n")
                && result.err.isEmpty(), result);
        }
        for (int scalar : new int[] {0xa0, 0x2007, 0x202f}) {
            result = run("" + (char) scalar + ":quit\n42\n");
            require(result.status == 1 && result.out.equals("42\n") && !result.err.isEmpty(), result);
        }
        System.out.println("PASS\tjava-whitespace");
        result = run(":trace instructions\n(+ 20 22)\n:trace off\n:trace clear\n:trace show\n");
        require(result.status == 0 && result.out.startsWith("trace ") && result.out.endsWith("42\n")
            && result.err.isEmpty(), result);
        result = run(":trace instructions\n42\n:reset\n:trace instructions\n43\n:trace off\n");
        require(result.status == 0 && result.out.split("会话已重置\n", 2)[1].startsWith("trace ")
            && result.out.endsWith("43\n") && result.err.isEmpty(), result);
        System.out.println("PASS\tautomatic-trace");
        result = run(":trace instructions\n(let loop ((n 200)) (if (= n 0) 41 (loop (- n 1))))\n42\n:trace clear\n43\n:trace off\n");
        require(result.status == 0 && result.err.isEmpty(), result);
        String second=result.out.split("41\n",2)[1], third=second.split("42\n",2)[1];
        require(second.startsWith("trace ") && third.startsWith("trace ") && third.endsWith("43\n"), result);
        long previous=-1; int count=0;
        for(String line:result.out.split("\n"))if(line.startsWith("trace ")) {
            long current=Long.parseLong(line.substring(6,line.indexOf(' ',6)));
            require(current>previous,result); previous=current; count++;
        }
        require(count>1024,result);
        System.out.println("PASS\tconsecutive-trace");
        result = run(":error\n:bt\n42\n");
        require(result.status == 0 && result.out.equals("没有未捕获错误\n调用栈为空\n42\n") && result.err.isEmpty(), result);
        System.out.println("PASS\tempty-diagnostics");
        result = run(":break f\n:break sample.ss:12\n:breakpoints\n:quit\n");
        require(result.status == 0 && result.out.equals("断点 1\n断点 2\n1 f\n2 sample.ss:12\n") && result.err.isEmpty(), result);
        System.out.println("PASS\tbreakpoint-list");
    }
}
