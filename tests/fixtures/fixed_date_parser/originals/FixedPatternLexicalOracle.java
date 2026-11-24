import java.util.*;import java.text.*;
public class FixedPatternLexicalOracle {
 static final String P="EEE MMM dd HH:mm:ss zzz yyyy";
 static SimpleDateFormat formatter(){SimpleDateFormat f=new SimpleDateFormat(P);f.setTimeZone(TimeZone.getTimeZone("UTC"));return f;}
 static String units(String s){if(s==null)return "<null>";StringJoiner j=new StringJoiner(",");for(char c:s.toCharArray())j.add(String.format("%04x",(int)c));return j.toString();}
 static void test(String label,String input){try{ParsePosition pos=new ParsePosition(0);Date d=formatter().parse(input,pos);if(d!=null)System.out.println(label+"|OK|"+d.getTime()+"|index="+pos.getIndex()+"|error="+pos.getErrorIndex());else{try{formatter().parse(input);throw new Error("inconsistent parse");}catch(ParseException e){System.out.println(label+"|FAIL|index="+pos.getIndex()+"|error="+pos.getErrorIndex()+"|offset="+e.getErrorOffset()+"|message="+units(e.getMessage()));}}}catch(Throwable e){System.out.println(label+"|"+e.getClass().getName()+"|message="+units(e.getMessage()));}}
 public static void main(String[]a)throws Exception{Locale.setDefault(Locale.US);TimeZone.setDefault(TimeZone.getTimeZone("UTC"));
 java.lang.reflect.Method use=SimpleDateFormat.class.getDeclaredMethod("useDateFormatSymbols");use.setAccessible(true);java.lang.reflect.Field flag=SimpleDateFormat.class.getDeclaredField("useDateFormatSymbols");flag.setAccessible(true);SimpleDateFormat actual=formatter();System.out.println("branch|calendar="+actual.getCalendar().getClass().getName()+"|flag="+flag.getBoolean(actual)+"|helper="+use.invoke(actual));
 test("narrow-month","Thu F 01 00:00:00 UTC 1970");test("narrow-weekday","M Jan 01 00:00:00 UTC 1970");test("nan-year","Thu Jan 01 00:00:00 UTC NaN");test("infinity-year","Thu Jan 01 00:00:00 UTC ∞");
 test("full-names","Thursday January 1 0:0:0 UTC 1970");
 test("partial-weekday","Thurs Jan 01 00:00:00 UTC 1970");
 test("partial-month","Thu Marvellous 01 00:00:00 UTC 1970");
 test("uppercase","THURSDAY JANUARY 01 00:00:00 utc 1970");
 test("leading-space"," Thu Jan 01 00:00:00 UTC 1970");
 test("double-month-space","Thu  Jan 01 00:00:00 UTC 1970");
 test("tab-literal","Thu\tJan 01 00:00:00 UTC 1970");
 test("extra-day-space","Thu Jan  01 00:00:00 UTC 1970");
 test("tab-before-day","Thu Jan \t01 00:00:00 UTC 1970");
 test("newline-before-day","Thu Jan \n01 00:00:00 UTC 1970");
 test("extra-zone-space","Thu Jan 01 00:00:00  UTC 1970");
 test("widths","Thu Jan 1 2:3:4 UTC 1970");
 test("wide-numbers","Thu Jan 00001 0000:0000:0000 UTC 1970");
 test("negative-fields","Thu Jan -1 -2:-3:-4 UTC 1970");
 test("plus-day","Thu Jan +1 00:00:00 UTC 1970");
 test("plus-year","Thu Jan 01 00:00:00 UTC +1970");
 test("decimal-day","Thu Jan 01.5 00:00:00 UTC 1970");
 test("grouping-day","Thu Jan 0,1 00:00:00 UTC 1970");
 test("grouping-year","Thu Jan 01 00:00:00 UTC 1,970");
 test("decimal-year","Thu Jan 01 00:00:00 UTC 1970.9");
 test("exponent-year","Thu Jan 01 00:00:00 UTC 1e3");
 test("year-missing","Thu Jan 01 00:00:00 UTC");
 test("year-empty","Thu Jan 01 00:00:00 UTC ");
 test("trailing","Thu Jan 01 00:00:00 UTC 1970ignored");
 test("zone-invalid","Thu Jan 01 00:00:00 ZZZ 1970");
 test("colon-invalid","Thu Jan 01 00-00:00 UTC 1970");
 test("zone-prefix-junk","Thu Jan 01 00:00:00 UTCjunk 1970");
 test("null",null);test("empty","");
 test("malformed-weekday","\ud800hu Jan 01 00:00:00 UTC 1970");
 test("malformed-trailing","Thu Jan 01 00:00:00 UTC 1970\ud800");
 test("nul-month","Thu Ja\0n 01 00:00:00 UTC 1970");
 Locale ru=Locale.forLanguageTag("ru-RU");Locale.setDefault(Locale.Category.FORMAT,ru);
 test("russian-format-month","четверг января 01 00:00:00 UTC 1970");test("russian-standalone-month","четверг январь 01 00:00:00 UTC 1970");
 SimpleDateFormat raw=new SimpleDateFormat(P,DateFormatSymbols.getInstance(ru));raw.setTimeZone(TimeZone.getTimeZone("UTC"));ParsePosition rawPos=new ParsePosition(0);Date rawDate=raw.parse("четверг январь 01 00:00:00 UTC 1970",rawPos);System.out.println("symbols-constructor|calendar="+raw.getCalendar().getClass().getName()+"|flag="+flag.getBoolean(raw)+"|helper="+use.invoke(raw)+"|standaloneSuccess="+(rawDate!=null)+"|error="+rawPos.getErrorIndex());System.out.println("russian-raw-month0|"+DateFormatSymbols.getInstance(ru).getMonths()[0]);
 }
}