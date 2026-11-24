import java.text.*;
import java.util.*;
public class FormatterStateOracle {
    static void probe(SimpleDateFormat formatter,String input) {
        ParsePosition pos=new ParsePosition(0);
        Date date=formatter.parse(input,pos);
        System.out.println((date==null?"null":date.getTime())+"|"+pos.getIndex()+"|"+pos.getErrorIndex()+"|"+formatter.getTimeZone().getID());
    }
    public static void main(String[] args) {
        TimeZone.setDefault(TimeZone.getTimeZone("UTC"));
        SimpleDateFormat formatter=new SimpleDateFormat("EEE MMM dd HH:mm:ss zzz yyyy",Locale.US);
        TimeZone.setDefault(TimeZone.getTimeZone("Asia/Shanghai"));
        probe(formatter,"Thu Jan 01 00:00:00 CST x");
        TimeZone.setDefault(TimeZone.getTimeZone("America/Chicago"));
        probe(formatter,"Thu Jan 01 00:00:00 CST 1970");
        probe(formatter,"Thu Jan 01 00:00:00 GMT+01:00 1970");
        probe(formatter,"Thu Jan 01 00:00:00 CST 1970");
    }
}
