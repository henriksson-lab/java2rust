import java.text.*;import java.util.*;
public class FixedNumberOracle {
 static String units(String s){StringJoiner j=new StringJoiner(",");for(char c:s.toCharArray())j.add(String.format("%04x",(int)c));return j.toString();}
 static void probe(Locale locale,String value)throws Exception{SimpleDateFormat f=new SimpleDateFormat("EEE MMM dd HH:mm:ss zzz yyyy",locale);NumberFormat n=f.getNumberFormat();ParsePosition p=new ParsePosition(0);Number v=n.parse(value,p);System.out.println(locale.toString()+"\t"+units(value)+"\t"+(v==null?"FAIL":v.getClass().getName()+":"+v.intValue())+"\t"+p.getIndex()+"\t"+p.getErrorIndex());}
 public static void main(String[] a)throws Exception {
  for(String s:new String[]{"2147483648","4294967295","9223372036854775807","9223372036854775808","-9223372036854775808","-9223372036854775809","18446744073709551616","1E3","1E-3","1E+3","1e3","NaN","∞","-∞"," 1","\t1","٠١","01.5","0,1","-0","-000000000000000000000000000001"})probe(Locale.US,s);
  for(String s:new String[]{"01","٠١","-1","؜-1","1E3","١اس٣"})probe(Locale.forLanguageTag("ar-EG"),s);
 }
}
