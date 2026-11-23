import java.util.*;import java.text.*;
public class DateOwnerOracle {
 static void out(String k,Object v){System.out.println(k+":"+v);}
 static String units(String s){StringJoiner j=new StringJoiner(",");for(char c:s.toCharArray())j.add(String.format("%04x",(int)c));return j.toString();}
 public static void main(String[]x)throws Exception {
  Locale.setDefault(Locale.Category.FORMAT,Locale.US);TimeZone.setDefault(TimeZone.getTimeZone("UTC"));
  Date a=new Date(0),alias=a,b=new Date(0),clone=(Date)a.clone();
  out("identity",(a==alias)+","+(a==b)+","+(a==clone));out("equals",a.equals(b)+","+a.equals(clone)+","+a.equals(null)+","+a.equals("date"));
  out("time",a.getTime());out("hash0",a.hashCode());Date modern=new Date(1700000000123L);out("modern",modern.getTime()+","+modern.hashCode());
  out("class",a.getClass().getName());out("parent",a.getClass().getSuperclass().getName());StringJoiner interfaces=new StringJoiner(",");for(Class<?> c:a.getClass().getInterfaces())interfaces.add(c.getName());out("interfaces",interfaces);
  String text1=a.toString(),text2=a.toString();out("UTCtext",text1);out("textidentity",text1==text2);
  Locale.setDefault(Locale.Category.FORMAT,Locale.FRANCE);out("Frenchtext",a.toString());Locale.setDefault(Locale.Category.DISPLAY,Locale.JAPAN);out("JapanDisplaytext",a.toString());
  TimeZone.setDefault(TimeZone.getTimeZone("America/New_York"));out("NYtext",a.toString());out("timeAfterZone",a.getTime());
  alias.setTime(1234);out("mutationAliases",a.getTime()+","+b.getTime()+","+clone.getTime());
  ParseException direct=new ParseException("x\ud800y",-3);out("parseClass",direct.getClass().getName());out("parseParent",direct.getClass().getSuperclass().getName());out("parseOffset",direct.getErrorOffset());out("parseText",units(direct.getMessage()));out("checked",(direct instanceof Exception)+","+RuntimeException.class.isInstance(direct));
  Locale.setDefault(Locale.Category.FORMAT,Locale.US);try {new SimpleDateFormat("EEE MMM dd HH:mm:ss zzz yyyy").parse("Thu Xxx\ud800 01 00:00:00 UTC 1970");}catch(ParseException e){out("failedOffset",e.getErrorOffset());out("failedMessageUnits",units(e.getMessage()));}
 }
}