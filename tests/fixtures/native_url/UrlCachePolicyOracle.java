import java.lang.reflect.Field;
import java.util.Properties;
import java.security.Security;

/** Property setup and original cache-policy getters only; no parsing algorithm. */
public class UrlCachePolicyOracle {
    private static String decode(String encoded) {
        if (encoded.equals("NULL")) return null;
        if (encoded.equals("-")) return "";
        String[] fields = encoded.split(",", -1);
        char[] units = new char[fields.length];
        for (int i = 0; i < fields.length; i++) units[i] = (char) Integer.parseInt(fields[i], 16);
        return new String(units);
    }
    public static void main(String[] args) throws Exception {
        if (args.length != 5) throw new IllegalArgumentException("id and four UTF16 property values required");
        Field field = Security.class.getDeclaredField("props");
        field.setAccessible(true);
        Properties raw = (Properties) field.get(null);
        String[] securityKeys = {"networkaddress.cache.ttl", "networkaddress.cache.negative.ttl"};
        String[] systemKeys = {"sun.net.inetaddr.ttl", "sun.net.inetaddr.negative.ttl"};
        for (int i = 0; i < 2; i++) {
            String security = decode(args[i + 1]);
            if (security == null) raw.remove(securityKeys[i]);
            else Security.setProperty(securityKeys[i], security);
            String system = decode(args[i + 3]);
            if (system == null) System.clearProperty(systemKeys[i]);
            else System.setProperty(systemKeys[i], system);
        }
        // These wrong-namespace System values must never stand in for Security
        // properties or the documented sun.net.inetaddr.* fallback keys.
        System.setProperty("networkaddress.cache.ttl", "31415");
        System.setProperty("networkaddress.cache.negative.ttl", "27182");
        Class<?> policy = Class.forName("sun.net.InetAddressCachePolicy");
        Object positive = policy.getMethod("get").invoke(null);
        Object negative = policy.getMethod("getNegative").invoke(null);
        System.out.println(args[0] + "\t" + positive + "\t" + negative);
    }
}
