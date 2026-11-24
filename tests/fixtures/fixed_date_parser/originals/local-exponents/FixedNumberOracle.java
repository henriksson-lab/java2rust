import java.text.*;import java.util.*;
public class FixedNumberOracle {
 static String units(String s){StringJoiner j=new StringJoiner(",");for(char c:s.toCharArray())j.add(String.format("%04x",(int)c));return j.toString();}
 static void probe(Locale locale,String value)throws Exception{SimpleDateFormat f=new SimpleDateFormat("EEE MMM dd HH:mm:ss zzz yyyy",locale);NumberFormat n=f.getNumberFormat();ParsePosition p=new ParsePosition(0);Number v=n.parse(value,p);System.out.println(locale.toString()+"\t"+units(value)+"\t"+(v==null?"FAIL":v.getClass().getName()+":"+v.intValue())+"\t"+p.getIndex()+"\t"+p.getErrorIndex());}
 public static void main(String[] a)throws Exception {
  for(String s:new String[]{"١اس-٣","١اس؜-٣","١اس+٣","؜-∞","NaN"})probe(Locale.forLanguageTag("ar-EG"),s);
 }
}
