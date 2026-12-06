import java.nio.charset.*;
public class CharsetAccessorProbe {
  static int calls;
  static class Probe extends Charset {
    Probe(String name) { super(name, null); }
    public boolean contains(Charset value) { throw new IllegalStateException("test-only contains"); }
    public CharsetEncoder newEncoder() { throw new IllegalStateException("test-only encoder"); }
    public CharsetDecoder newDecoder() { throw new IllegalStateException("test-only decoder"); }
    String ownName() { return name(); }
    String thisName() { return this.name(); }
    String superName() { return super.name(); }
    String ownText() { return toString(); }
    String thisText() { return this.toString(); }
    String superText() { return super.toString(); }
  }
  static String typedName(Probe value) { return value.name(); }
  static String typedText(Probe value) { return value.toString(); }
  static Probe next(Probe value) { calls++; return value; }
  public static int run() {
    String input = new String("x-probe");
    Probe p = new Probe(input);
    if (typedName(p) != input) return 1;
    if (typedText(p) != input) return 2;
    if (p.ownName() != input || p.thisName() != input || p.superName() != input) return 3;
    if (p.ownText() != input || p.thisText() != input || p.superText() != input) return 4;
    calls = 0;
    if (next(p).name() != input || calls != 1) return 5;
    try { next(null).toString(); return 6; }
    catch (NullPointerException expected) { if (calls != 2) return 7; }
    return 0;
  }
  public static void main(String[] args) {
    int result=run();
    if (result != 0) throw new IllegalStateException("accessors " + result);
    System.out.println(result);
  }
}
