import java.util.regex.Pattern;
public class AnonymousFieldOwnerSyncProbe {
 String pattern;
 interface Matcher { boolean matches(CharSequence input); }
 static Matcher shared;
 static Matcher make(final String regex) { return new Matcher() {
  private final Pattern pattern = Pattern.compile(regex);
  public boolean matches(CharSequence input) { return pattern.matcher(input).find(); }
 }; }
 public static int run() {
  Matcher first = make("ab"); Matcher second = make("xy"); shared = first; Matcher alias = shared;
  if (!alias.matches("zab") || alias.matches("zz")) return 1;
  if (!second.matches("xy") || second.matches("ab")) return 2;
  if (alias != first || first == second) return 3;
  return 0;
 }
 public static void main(String[] args) { int code = run(); System.out.println(code); if(code != 0) throw new AssertionError(code); }
}
