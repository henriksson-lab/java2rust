public class AnonymousEscapedFieldHelperSyncProbe {
 static class Base {
  public int read() { return 0; }
  public String text() { return "base"; }
  public int scopes(int read_pos) { return 0; }
  public int names(int self) { return 0; }
 }
 static Base shared;
 static Base make(final int value) { return new Base() {
  private final int stored = value;
  private final String ReadPos = "own";
  private int helper(int Value, int value) { return this.stored + Value + value; }
  private int identity(int ReadPos, int read_pos) { return ReadPos; }
  private int reverse(int read_pos, int ReadPos) { return read_pos; }
  public int read() { return helper(2, 3) + identity(11, 19) + reverse(13, 17) + value; }
  public String text() { String ReadPos = "local"; return ReadPos; }
  public int scopes(int read_pos) {
   String before = ReadPos;
   { String ReadPos = "local";
    if (!ReadPos.equals("local")) return 1;
    if (read_pos != 4) return 2;
   }
   if (!ReadPos.equals("own") || !before.equals("own")) return 3;
   return 0;
  }
  public int names(int self) { int self__ = 3; return self + self__; }
 }; }
 static Base makeReceiver(final String value) { return new Base() {
  public int read() {
   int before = value.length();
   String value = "longer";
   return value.length() + before;
  }
 }; }
 public static int run() {
  Base first = make(3); Base second = make(7); shared = first; Base alias = shared;
  if (alias.read() != 35 || second.read() != 43) return 1;
  if (alias != first || first == second) return 2;
  if (!alias.text().equals("local")) return 3;
  if (alias.scopes(4) != 0 || second.scopes(4) != 0) return 4;
  if (alias.names(5) != 8) return 5;
  if (makeReceiver("lo").read() != 8) return 6;
  return 0;
 }
 public static void main(String[] args) { int code = run(); System.out.println(code); if(code != 0) throw new AssertionError(code); }
}
