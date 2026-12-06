import java.nio.charset.*;
import java.util.*;
public class CharsetStateOriginalProbe {
  static class C extends Charset {
    C(String n, String[] a) { super(n,a); }
    public boolean contains(Charset c) { return c == this; }
    public CharsetEncoder newEncoder() { throw new Error("not requested"); }
    public CharsetDecoder newDecoder() { throw new Error("not requested"); }
  }
  static String outcome(String n, String[] a) {
    try { new C(n,a); return "OK"; }
    catch (IllegalCharsetNameException e) { return "IllegalCharsetNameException:" + e.getCharsetName(); }
    catch (NullPointerException e) { return "NullPointerException"; }
  }
  public static void main(String[] args) {
    for (String n : new String[]{"ISO-8859-1","US-ASCII","UTF-8"})
      System.out.println("identity-skip:"+n+":"+outcome(n,new String[]{null,"!"})+":"+outcome(new String(n),new String[]{null,"!"}));
    System.out.println("utf16:"+outcome("UTF-16",new String[]{"!"}));
    System.out.println("order:"+outcome("!",new String[]{null})+":"+outcome(null,new String[]{"!"})+":"+outcome("custom",new String[]{"!",null})+":"+outcome("custom",new String[]{null,"!"}));
    String name = new String("custom"); String old = new String("same"); String[] aliases={old,"same","A","a"}; C c = new C(name,aliases);
    aliases[0]="changed"; aliases[1]=null;
    Set<String> set=c.aliases(); aliases[0]="later";
    System.out.println("state:"+(c.name()==name)+":"+(c.toString()==name)+":"+(set==c.aliases())+":"+set.contains("changed")+":"+set.contains(null)+":"+set.contains("later")+":"+set.contains("A")+":"+set.contains("a"));
    try { set.add("changed"); throw new Error("mutable"); } catch (UnsupportedOperationException ok) { System.out.println("unmodifiable=true"); }
    C x=new C(new String("X"),null), x2=new C(new String("X"),null), lower=new C("x",null);
    System.out.println("value:"+x.equals(x2)+":"+x.equals(lower)+":"+(x.hashCode()=="X".hashCode())+":"+x.compareTo(lower)+":"+x.equals(null)+":"+x.equals("X"));
  }
}
