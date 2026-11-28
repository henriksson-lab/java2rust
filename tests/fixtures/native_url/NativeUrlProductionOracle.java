import java.nio.file.Files;
import java.nio.file.Path;
import java.security.Security;
/** Thin configuration/entry adapter; all URL behavior is in the unchanged probe. */
public class NativeUrlProductionOracle {
    public static void main(String[] args) throws Exception {
        Path hosts = Files.createTempFile("java2rust-native-url-production-", ".hosts");
        try {
            Files.writeString(hosts, "127.0.0.7 Example example\n");
            System.setProperty("jdk.net.hosts.file", hosts.toString());
            Security.setProperty("networkaddress.cache.ttl", "0");
            Security.setProperty("networkaddress.cache.negative.ttl", "0");
            System.out.println(NativeUrlProductionProbe.run());
        } finally { Files.deleteIfExists(hosts); }
    }
}
