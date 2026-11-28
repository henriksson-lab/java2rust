import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;

/** Independent original-JDK observer. Input and output text retain UTF16 units. */
public class UrlParserOracle {
    static String decode(String text) {
        if (text.equals("NULL")) return null;
        if (text.equals("-")) return "";
        StringBuilder s = new StringBuilder();
        for (String unit : text.split(",", -1)) s.append((char) Integer.parseInt(unit, 16));
        return s.toString();
    }
    static String encode(String text) {
        if (text == null) return "NULL";
        if (text.isEmpty()) return "-";
        StringBuilder s = new StringBuilder();
        for (int i=0; i<text.length(); i++) {
            if (i!=0) s.append(',');
            String unit = Integer.toHexString(text.charAt(i));
            for (int j=unit.length(); j<4; j++) s.append('0');
            s.append(unit);
        }
        return s.toString();
    }
    static void observe(String id, String input) {
        try {
            URL url = new URL(input);
            System.out.println(String.join("\t", id, "OK", encode(url.getProtocol()),
                encode(url.getAuthority()), encode(url.getUserInfo()), encode(url.getHost()),
                Integer.toString(url.getPort()), Integer.toString(url.getDefaultPort()),
                encode(url.getPath()), encode(url.getQuery()), encode(url.getRef()),
                encode(url.getFile()), encode(url.toExternalForm())));
        } catch (Throwable error) {
            Throwable cause = error.getCause();
            System.out.println(String.join("\t", id, "ERROR", error.getClass().getName(),
                encode(error.getMessage()), cause==null?"NULL":cause.getClass().getName(),
                encode(cause==null?null:cause.getMessage())));
        }
    }
    public static void main(String[] args) throws Exception {
        try (BufferedReader input = Files.newBufferedReader(Path.of(args[0]), StandardCharsets.US_ASCII)) {
            String line;
            while ((line=input.readLine())!=null) {
                if (line.isEmpty() || line.startsWith("#")) continue;
                String[] row = line.split("\t", -1);
                if (row.length!=2) throw new IllegalArgumentException("invalid fixture row");
                observe(row[0], decode(row[1]));
            }
        }
    }
}
