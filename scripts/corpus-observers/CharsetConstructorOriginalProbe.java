import java.nio.charset.*;
import java.util.*;

/** Original-JDK19 preparation only: constructor/state diagnostics, no codec algorithm. */
public class CharsetConstructorOriginalProbe {
  static String trace = "";
  static String name(String marker, String value) { trace += marker; return value; }
  static String[] aliases(String marker, String[] value) { trace += marker; return value; }
  static int field() { trace += "F"; return 1; }
  static class C extends Charset {
    final int field = field();
    C(String n, String[] a) {
      super(CharsetConstructorOriginalProbe.name("S",n),
            CharsetConstructorOriginalProbe.aliases("A",a));
      trace += "B";
    }
    public boolean contains(Charset c) { return c == this; }
    public CharsetEncoder newEncoder() { throw new Error("factory unexpectedly requested"); }
    public CharsetDecoder newDecoder() { throw new Error("factory unexpectedly requested"); }
  }
  static String units(String value) {
    if (value == null) return "null";
    StringBuilder out = new StringBuilder();
    char[] digits = "0123456789abcdef".toCharArray();
    for (int i=0; i<value.length(); i++) {
      if (i != 0) out.append(',');
      int u=value.charAt(i);
      out.append(digits[(u >>> 12) & 15]).append(digits[(u >>> 8) & 15]);
      out.append(digits[(u >>> 4) & 15]).append(digits[u & 15]);
    }
    return "["+out+"]";
  }
  static String error(Throwable e, String bad) {
    String out=e.getClass().getName()+"|message="+units(e.getMessage())+
      "|cause="+(e.getCause()==null ? "null" : e.getCause().getClass().getName());
    if (e instanceof IllegalCharsetNameException) {
      String observed=((IllegalCharsetNameException)e).getCharsetName();
      out += "|charset="+units(observed)+"|charsetSame="+(observed==bad)+
        "|messageSame="+(e.getMessage()==bad);
    }
    return out;
  }
  static void construct(String label, String n, String[] a, String bad) {
    trace="";
    try {
      C c=new C(n,a);
      System.out.println("ctor:"+label+"|OK|nameSame="+(c.name()==n)+
        "|textSame="+(c.toString()==n)+"|trace="+trace);
    } catch (Throwable e) {
      System.out.println("ctor:"+label+"|"+error(e,bad)+"|trace="+trace);
    }
  }
  static void outerOrder(String label, String n, String[] a, String bad) {
    trace="";
    try {
      new C(name("N",n), aliases("L",a));
      System.out.println("order:"+label+"|OK|trace="+trace);
    } catch (Throwable e) {
      System.out.println("order:"+label+"|"+error(e,bad)+"|trace="+trace);
    }
  }
  static void mutation(String label, Runnable action) {
    try { action.run(); System.out.println("mutation:"+label+"|OK"); }
    catch (Throwable e) { System.out.println("mutation:"+label+"|"+error(e,null)); }
  }
  public static void main(String[] args) {
    String bang = new String("!");
    for (String n : new String[]{"ISO-8859-1","US-ASCII","UTF-8"}) {
      construct("literal-"+n,n,new String[]{null,bang},null);
      construct("dynamic-"+n,new String(n),new String[]{null,bang},null);
      construct("dynamic-illegal-"+n,new String(n),new String[]{bang,null},bang);
    }
    construct("utf16-literal","UTF-16",new String[]{bang},bang);
    construct("null-name",null,new String[]{bang},null);
    construct("null-aliases",new String("custom"),null,null);
    construct("empty-aliases",new String("custom"),new String[0],null);
    construct("digit-name",new String("9"),null,null);
    construct("later-punctuation",new String("X-+:_."),null,null);
    String[] invalid={"","-x","+x",":x","_x",".x","\u00e9","X\u00e9","\ud800","X\udc00","\u0000"};
    for (int i=0;i<invalid.length;i++) {
      String bad=new String(invalid[i]);
      construct("bad-name-"+i,bad,new String[]{null},bad);
      construct("bad-alias-"+i,new String("custom"),new String[]{"valid",bad,null},bad);
    }
    construct("alias-null-first",new String("custom"),new String[]{null,bang},null);
    construct("alias-invalid-first",new String("custom"),new String[]{bang,null},bang);
    outerOrder("success",new String("custom"),new String[]{"valid"},null);
    outerOrder("bad-name",bang,new String[]{null},bang);
    outerOrder("null-alias",new String("custom"),new String[]{null},null);
    trace="";
    try { new C(bang,null); throw new Error("invalid name accepted"); }
    catch (IllegalCharsetNameException e) {
      Throwable sentinel=new Error("cause sentinel");
      boolean initial=e.getCause()==null;
      System.out.println("cause:illegal|initialNull="+initial+"|initSame="+(e.initCause(sentinel)==e)+"|retained="+(e.getCause()==sentinel));
    }
    Set<String> set=new C(new String("custom"),new String[]{"same"}).aliases();
    mutation("add-existing",()->set.add("same"));
    mutation("remove-missing",()->set.remove("missing"));
    mutation("clear",()->set.clear());
    mutation("addAll-empty",()->set.addAll(Collections.emptySet()));
    mutation("removeAll-empty",()->set.removeAll(Collections.emptySet()));
    mutation("retainAll-superset",()->set.retainAll(Collections.singleton("same")));
    mutation("removeIf-false",()->set.removeIf(value->false));
    Iterator<String> before=set.iterator();
    mutation("iterator-remove-before",()->before.remove());
    Iterator<String> after=set.iterator(); after.next();
    mutation("iterator-remove-after",()->after.remove());
  }
}
