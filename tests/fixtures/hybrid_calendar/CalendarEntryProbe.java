import java.text.*;import java.util.*;
public final class CalendarEntryProbe {
 static final String PATTERN="EEE MMM dd HH:mm:ss zzz yyyy";
 static void probe(String label,String text)throws Exception{
   SimpleDateFormat format=new SimpleDateFormat(PATTERN);
   ParsePosition pos=new ParsePosition(0);Date date=format.parse(text,pos);
   if(date==null)throw new AssertionError(label+" parse failure at "+pos.getErrorIndex());
   GregorianCalendar c=new GregorianCalendar(TimeZone.getTimeZone("UTC"),Locale.US);c.setTime(date);
   System.out.printf(Locale.ROOT,"%s|%s|%d|era%d %04d-%02d-%02d %02d:%02d:%02d|consumed%d%n",label,text,date.getTime(),c.get(Calendar.ERA),c.get(Calendar.YEAR),c.get(Calendar.MONTH)+1,c.get(Calendar.DAY_OF_MONTH),c.get(Calendar.HOUR_OF_DAY),c.get(Calendar.MINUTE),c.get(Calendar.SECOND),pos.getIndex());
 }
 public static void main(String[]args)throws Exception{
   Locale.setDefault(Locale.Category.FORMAT,Locale.US);TimeZone.setDefault(TimeZone.getTimeZone("UTC"));
   probe("epoch","Thu Jan 01 00:00:00 UTC 1970");
   probe("short24","Thu Jan 01 00:00:00 UTC 24");probe("year0","Thu Jan 01 00:00:00 UTC 0");probe("negative1","Thu Jan 01 00:00:00 UTC -1");
   probe("julian1500leap","Thu Feb 29 00:00:00 UTC 1500");probe("gregorian1700notleap","Thu Feb 29 00:00:00 UTC 1700");
   probe("oct4","Thu Oct 04 00:00:00 UTC 1582");probe("oct5gap","Thu Oct 05 00:00:00 UTC 1582");probe("oct10gap","Thu Oct 10 00:00:00 UTC 1582");probe("oct14gap","Thu Oct 14 00:00:00 UTC 1582");probe("oct15","Thu Oct 15 00:00:00 UTC 1582");
   probe("sep40","Thu Sep 40 00:00:00 UTC 1582");probe("sep50","Thu Sep 50 00:00:00 UTC 1582");probe("oct0","Thu Oct 00 00:00:00 UTC 1582");
   probe("oct4plus24","Thu Oct 04 24:00:00 UTC 1582");probe("oct15minus24","Thu Oct 15 -24:00:00 UTC 1582");
   probe("oct15minus1sec","Thu Oct 15 00:00:-1 UTC 1582");probe("oct4plus86400sec","Thu Oct 04 00:00:86400 UTC 1582");
   probe("ordinaryoverflow","Thu Jan 32 25:61:61 UTC 1970");probe("ordinarydayzero","Thu Mar 00 00:00:00 UTC 2024");probe("ordinarynegativehour","Thu Jan 01 -1:00:00 UTC 1970");
   probe("cutoverplus0200","Thu Oct 15 00:00:00 +0200 1582");probe("cutoverminus0200","Thu Oct 04 23:00:00 -0200 1582");
   System.out.println("PASS cases=23");
 }
}
