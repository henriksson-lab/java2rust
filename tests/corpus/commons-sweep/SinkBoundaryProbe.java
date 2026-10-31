package sweep.sinks;
import java.io.BufferedReader;
import java.io.StringReader;
import java.io.IOException;
import java.math.BigInteger;
import java.util.function.Consumer;
public class SinkBoundaryProbe {
    static int calls;
    static String next(String text) { calls++; return text; }
    static final Consumer<String> OUT = text -> System.out.println(next(text));
    static final Consumer<String> ERR = text -> System.err.println(next(text));
    static String read(String text) throws IOException {
        BufferedReader reader = new BufferedReader(new StringReader(text));
        String line = reader.readLine();
        reader.close();
        return line;
    }
    static int carriageReturnCase() throws IOException {
        return "one".equals(read("one\rtwo")) ? 0 : 1;
    }
    static int isolatedSurrogateCase() {
        try { return "\ud800".equals(read("\ud800\nnext")) ? 0 : 1; }
        catch (IOException error) { return 2; }
    }
    public static int run() throws IOException {
        OUT.accept("caf\u00e9");
        OUT.accept(null);
        ERR.accept("error");
        if (calls != 3) return 1;
        if (!"one".equals(read("one\r\ntwo"))) return 2;
        if (read("") != null) return 3;
        if (!"\ud83d\ude03".equals(read("\ud83d\ude03\nnext"))) return 4;
        try { new BigInteger("bad"); return 5; }
        catch (NumberFormatException error) {
            String message = error.getMessage();
            if (message == null) return 6;
            OUT.accept(message);
        }
        int readerCases = carriageReturnCase() + 10 * isolatedSurrogateCase();
        if (readerCases != 0) return 100 + readerCases;
        return 0;
    }
    public static void main(String[] args) throws IOException { System.out.println(run()); }
}
