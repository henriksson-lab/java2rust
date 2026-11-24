import java.text.*;import java.util.*;
public class FixedNumberOracle {
 static String units(String s){StringJoiner j=new StringJoiner(",");for(char c:s.toCharArray())j.add(String.format("%04x",(int)c));return j.toString();}
 static void probe(Locale locale,String value)throws Exception{SimpleDateFormat f=new SimpleDateFormat("EEE MMM dd HH:mm:ss zzz yyyy",locale);NumberFormat n=f.getNumberFormat();ParsePosition p=new ParsePosition(0);Number v=n.parse(value,p);System.out.println(locale.toString()+"\t"+units(value)+"\t"+(v==null?"FAIL":v.getClass().getName()+":"+v.intValue())+"\t"+p.getIndex()+"\t"+p.getErrorIndex());}
 public static void main(String[] a)throws Exception {
  for(String s:new String[]{"1E1000001","1E2147483647","1E2147483648","1E4294967296","1E-2147483648","1E-2147483649","1E99999999999999999999","0E99999999999999999999","1E000000000000000000000000000003"})probe(Locale.US,s);
 }
}
