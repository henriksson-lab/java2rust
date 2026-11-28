import java.net.*;
import java.nio.file.*;
import java.security.Security;
import java.util.*;
/** Mutable hosts file + original public calls only; no cache implementation. */
public class UrlAddressCacheOracle {
    static String observe(String host) {
        try {InetAddress a=InetAddress.getByName(host);StringBuilder b=new StringBuilder();for(byte v:a.getAddress())b.append(String.format(Locale.ROOT,"%02x",v&255));return (a instanceof Inet4Address?"4:":"6:")+b+":"+a.hashCode();}
        catch(Exception error){return "ERROR:"+error.getClass().getName();}
    }
    public static void main(String[] args)throws Exception {
        Security.setProperty("networkaddress.cache.ttl",args[1]);Security.setProperty("networkaddress.cache.negative.ttl",args[1]);
        Path file=Path.of(args[0]);Files.writeString(file,"127.0.0.2 cache-host\n");
        System.out.println("positive-before\t"+observe("cache-host"));URL old=new URL("http://cache-host/a");
        System.out.println("url-hash-before\t"+old.hashCode());
        Files.writeString(file,"127.0.0.3 cache-host\n");System.out.println("positive-after\t"+observe("cache-host"));
        System.out.println("url-hash-after\t"+old.hashCode());System.out.println("url-equals-fresh\t"+old.equals(new URL("http://cache-host/a")));
        System.out.println("negative-before\t"+observe("becomes-known"));Files.writeString(file,"127.0.0.3 cache-host\n127.0.0.4 becomes-known\n");
        System.out.println("negative-after\t"+observe("becomes-known"));
    }
}
