import java.util.regex.Pattern;
import java.util.regex.PatternSyntaxException;
import java.util.function.Function;
import java.util.function.BiFunction;
public final class CheckedStringSplitProbe {
 static int effects;
 static String current;
 static String[] saved;
 static boolean same(String[] a,String[] b){if(a.length!=b.length)return false;for(int i=0;i<a.length;i++){if(a[i]==null){if(b[i]!=null)return false;}else if(!a[i].equals(b[i]))return false;}return true;}
 static String receiver(boolean nil){effects=effects*10+1;return nil?null:"a|b|";}
 static String regex(String p){effects=effects*10+2;return p;}
 static int limit(){effects=effects*10+3;return -1;}
 static String failRegex(){effects=effects*10+2;throw new IllegalStateException();}
 static String clear(){current="rebound";return "\\|";}
 static String[] splitReturn(String text,String regex,int limit){return text.split(regex,limit);}
 public static int run(){
  if(!same("|a||".split("\\|"),new String[]{"","a"}))return 1;
  if(!same("|a||".split("[|]",-1),new String[]{"","a","",""}))return 2;
  if(!same("a+b++".split("\\+",2),new String[]{"a","b++"}))return 3;
  if(!same("a+b++".split("[+]",0),new String[]{"a","b"}))return 4;
  if(!same("  a b  ".split("\\s+",-1),new String[]{"","a","b",""}))return 5;
  if(!same("ab".split("",-1),new String[]{"a","b",""}))return 6;
  if(!same("".split("",0),new String[]{""}))return 7;
  String pair="\ud83d\ude00";String[] halves=pair.split("",-1);
  if(halves.length!=3||halves[0].charAt(0)!='\ud83d'||halves[1].charAt(0)!='\ude00'||!halves[2].isEmpty())return 8;
  String raw="\ud800x\udc00";String[] units=raw.split("",0);
  if(units.length!=3||units[0].charAt(0)!='\ud800'||units[2].charAt(0)!='\udc00')return 9;
  if(!same(pair.split(".",-1),new String[]{"",""}))return 10;
  String original=new String("untouched");String[] first=original.split("z",0),second=original.split("z",0);
  if(first==second||first[0]!=original||second[0]!=original)return 11;
  if(original.split("t",1)[0]!=original)return 12;
  String[] alias=first;alias[0]="changed";if(!first[0].equals("changed")||second[0]!=original)return 13;
  effects=0;try{receiver(true).split(regex("["),limit());return 14;}catch(NullPointerException e){if(effects!=123)return 15;}
  effects=0;try{receiver(false).split(regex("["),limit());return 16;}catch(PatternSyntaxException e){if(effects!=123)return 17;}
  effects=0;try{receiver(true).split(failRegex(),limit());return 18;}catch(IllegalStateException e){if(effects!=12)return 19;}
  effects=0;try{receiver(false).split(regex(null),limit());return 20;}catch(NullPointerException e){if(effects!=123)return 21;}
  try{original.split("[",1);return 22;}catch(PatternSyntaxException e){}
  current="a|b";if(!same(current.split(clear(),-1),new String[]{"a","b"})||!current.equals("rebound"))return 23;
  if(!same(splitReturn("a|b|","\\|",-1),new String[]{"a","b",""}))return 24;
  Pattern p=Pattern.compile("\\|");if(!same(p.split("a|b|",-1),new String[]{"a","b",""}))return 25;
  if(Pattern.compile("z").split(original)[0]!=original)return 26;
  Function<String,String[]> bound="a|b"::split;
  if(!same(bound.apply("\\|"),new String[]{"a","b"}))return 27;
  BiFunction<String,String,String[]> unbound=String::split;
  if(!same(unbound.apply("a||","\\|"),new String[]{"a"}))return 28;
  BiFunction<String,Integer,String[]> withLimit="a|b|"::split;
  if(!same(withLimit.apply("\\|",-1),new String[]{"a","b",""}))return 29;
  effects=0;try{Function<String,String[]> bad=receiver(true)::split;return 30;}catch(NullPointerException e){if(effects!=1)return 31;}
  saved="a|b".split("[|]",-1);String[] savedAlias=saved;savedAlias[0]="shared";if(!saved[0].equals("shared"))return 32;
  return 0;
 }
 public static void main(String[]args){System.out.println(run());}
}
