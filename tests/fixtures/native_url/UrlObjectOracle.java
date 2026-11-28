import java.net.*;
import java.nio.file.*;
import java.util.*;

/** Thin original operations only. No native parser, resolver or hash algorithm. */
public class UrlObjectOracle {
    static String text(String hex) {
        if (hex.equals("-")) return "";
        StringBuilder out = new StringBuilder();
        for (String unit : hex.split(",")) out.append((char) Integer.parseInt(unit,16));
        return out.toString();
    }
    interface Operation { Object run() throws Exception; }
    static String observe(Operation op) {
        try { return String.valueOf(op.run()); }
        catch (Exception error) { return "ERROR:" + error.getClass().getName() + ":" + error.getMessage(); }
    }
    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.ROOT);
        for (String line : Files.readAllLines(Path.of(args[0]))) {
            if (line.isEmpty() || line.startsWith("#")) continue;
            String[] row = line.split("\\t",-1);
            URL left = new URL(text(row[1])), right = new URL(text(row[2]));
            System.out.println(row[0] + "\t" + observe(() -> left.equals(right))
                + "\t" + observe(() -> left.sameFile(right))
                + "\t" + observe(() -> left.hashCode())
                + "\t" + observe(() -> right.hashCode())
                + "\t" + observe(() -> left.equals(left))
                + "\t" + observe(() -> left.equals(null)));
        }
    }
}
