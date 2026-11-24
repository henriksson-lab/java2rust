import java.util.*;import java.text.*;
public class DateEntryOracle {
 static final String P="EEE MMM dd HH:mm:ss zzz yyyy";
 static void probe(String label,String input){try{Date d=new SimpleDateFormat(P).parse(input);System.out.println(label+"|OK|"+d.getTime());}catch(Throwable e){System.out.println(label+"|"+e.getClass().getName()+"|"+e.getMessage()+"|"+(e instanceof ParseException?((ParseException)e).getErrorOffset():-99));}}
 public static void main(String[] args){Locale.setDefault(Locale.Category.FORMAT,Locale.US);TimeZone.setDefault(TimeZone.getTimeZone("UTC"));
 probe("canonical","Thu Jan 01 00:00:00 UTC 1970");probe("wrongweekday","Mon Jan 01 00:00:00 UTC 1970");
 probe("trailing","Thu Jan 01 00:00:00 UTC 1970 ignored");probe("lenient","Thu Jan 32 25:61:61 UTC 1970");
 probe("badmonth","Thu Xxx 01 00:00:00 UTC 1970");probe("missingzone","Thu Jan 01 00:00:00 1970");probe("numericzone","Thu Jan 01 00:00:00 +0200 1970");probe("gmtoffset","Thu Jan 01 00:00:00 GMT+02:00 1970");probe("pst","Thu Jan 01 00:00:00 PST 1970");probe("pdtwinter","Thu Jan 01 00:00:00 PDT 1970");
 probe("shortyear","Thu Jan 01 00:00:00 UTC 24");probe("yearzero","Thu Jan 01 00:00:00 UTC 0");probe("julianleap","Tue Feb 29 00:00:00 UTC 1500");probe("cutover","Fri Oct 10 00:00:00 UTC 1582");
 probe("empty","");probe("null",null);probe("nul","Thu Jan 01 00:00:00 UTC 1970\0tail");probe("lowercase","thu jan 01 00:00:00 utc 1970");probe("leading"," Thu Jan 01 00:00:00 UTC 1970");
 TimeZone.setDefault(TimeZone.getTimeZone("America/New_York"));probe("explicitUTCwithNYdefault","Thu Jan 01 00:00:00 UTC 1970");
 Locale.setDefault(Locale.Category.FORMAT,Locale.FRANCE);probe("englishwithFrenchdefault","Thu Jan 01 00:00:00 UTC 1970");probe("french","jeu. janv. 01 00:00:00 UTC 1970");
 }
}