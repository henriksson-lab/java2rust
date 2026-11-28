import java.net.*;
import java.nio.file.*;
import java.util.*;
/** Independent original address calls, no native routing/resolution algorithms. */
public class UrlAddressOracle {
    public static void main(String[] args) throws Exception {
        var field=InetAddress.class.getDeclaredField("PLATFORM_LOOKUP_POLICY");field.setAccessible(true);
        var policy=(java.net.spi.InetAddressResolver.LookupPolicy)field.get(null);
        System.out.println("POLICY\t"+policy.characteristics());
        for(String line:Files.readAllLines(Path.of(args[0]))) {
            String[] r=line.split("\\t",-1);
            try {
                StringJoiner values=new StringJoiner(";");
                for(InetAddress address:InetAddress.getAllByName(UrlParserOracle.decode(r[1]))) {
                    StringBuilder bytes=new StringBuilder();
                    for(byte b:address.getAddress())bytes.append(String.format(Locale.ROOT,"%02x",b&255));
                    values.add((address instanceof Inet4Address?"4:":"6:")+bytes+":"+address.hashCode());
                }
                System.out.println(r[0]+"\t"+values);
            } catch(Exception error) {System.out.println(r[0]+"\tERROR:"+error.getClass().getName());}
        }
    }
}
