import java.nio.charset.*;

public class CharsetNameOracle {
    public static void main(String[] args) {
        if (!System.getProperty("java.version").equals("19.0.2")) throw new IllegalStateException("Pinned JDK19.0.2 required");
        for (int position=0;position<2;position++) {
            long hash=0xcbf29ce484222325L;
            int illegal=0, unsupported=0, supported=0;
            for (int unit=0;unit<=65535;unit++) {
                String name=(position==0 ? "" : "java-charset-probe-")+(char)unit;
                int result;
                try { Charset.forName(name); result=2; supported++; }
                catch (IllegalCharsetNameException ex) { result=0; illegal++; }
                catch (UnsupportedCharsetException ex) { result=1; unsupported++; }
                hash=(hash ^ result)*0x100000001b3L;
            }
            System.out.printf("%d\t%d\t%d\t%d\t%016x%n",position,illegal,unsupported,supported,hash);
        }
    }
}
