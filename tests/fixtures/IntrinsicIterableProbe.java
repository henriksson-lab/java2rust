import java.util.Arrays;
public class IntrinsicIterableProbe {
 interface Three<A,B,C,R>{R apply(A a,B b,C c);}
 static <A,B,C,R> R invoke(Three<A,B,C,R> f,A a,B b,C c){return f.apply(a,b,c);}
 static int select(char[] chars,int start,int length){return chars[start]+length;}
 static int read(char[] chars,int start,int length){return invoke(IntrinsicIterableProbe::select,chars,start,length);}
 static int total(int base,Iterable<? extends CharSequence> lines,char[] tail){int n=base;for(CharSequence line:lines)n+=line.length();return n+tail.length;}
 static int sum(int base,Iterable<? extends CharSequence> lines,char[] tail){return invoke(IntrinsicIterableProbe::total,base,lines,tail);}
 public static void main(String[] args){
  StringBuilder mutable=new StringBuilder("ab");
  Iterable<CharSequence> lines=Arrays.<CharSequence>asList(mutable,"c");
  mutable.append("d");
  if(sum(2,lines,new char[]{'x','y'})!=8)throw new AssertionError();
  if(read(new char[]{'a','b'},1,2)!=100)throw new AssertionError();
  System.out.println(0);
 }
}
