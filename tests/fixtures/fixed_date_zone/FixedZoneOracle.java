import java.text.*;
import java.util.*;
public class FixedZoneOracle {
    static String units(String value) {
        StringJoiner join = new StringJoiner(",");
        for(char unit:value.toCharArray()) join.add(String.format(Locale.ROOT,"%04x",(int)unit));
        return join.toString();
    }
    static void probe(String captured,String live,String suffix) {
        TimeZone.setDefault(TimeZone.getTimeZone(captured));
        SimpleDateFormat formatter = new SimpleDateFormat("EEE MMM dd HH:mm:ss zzz yyyy",Locale.US);
        TimeZone.setDefault(TimeZone.getTimeZone(live));
        String input="Thu Jan 01 00:00:00 "+suffix;
        ParsePosition position=new ParsePosition(0);
        Date result=formatter.parse(input,position);
        System.out.println(captured+"|"+live+"|"+units(input)+"|"+(result==null?"null":result.getTime())
            +"|"+position.getIndex()+"|"+position.getErrorIndex()+"|"+formatter.getTimeZone().getID());
    }
    public static void main(String[] args) {
        for(String suffix:new String[]{"GMT 1970","gmt 1970","GMT+1:00 1970","GMT+01:00 1970","GMT+001:00 1970",
            "GMT+24:00 1970","GMT+1:0 1970","GMT+1: 1970","GMT+ 1970","GMT+01:60 1970",
            "+0100 1970","+100 1970","+01:00 1970","+2400 1970","-0060 1970",
            "+01","GMT+1:","GMT+１:00 1970","Unknown 1970","UTCx 1970",
            "Eastern Standard Timex 1970","EST x"}) probe("UTC","UTC",suffix);
        probe("America/Chicago","Asia/Shanghai","CST 1970");
        probe("UTC","Asia/Shanghai","CST 1970");
        probe("UTC","UTC","CST 1970");
        probe("UTC","Asia/Shanghai","CST x");
        probe("America/New_York","UTC","EDT 1970");
        probe("America/New_York","UTC","EST 1970");
    }
}
