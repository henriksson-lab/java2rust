import java.util.regex.Pattern;
public class AnonymousFieldOwnerLocalProbe {
 String pattern;
 interface Matcher { boolean matches(CharSequence input); }
 
 static Matcher make(final String regex) { return new Matcher() {
  private final Pattern pattern = Pattern.compile(regex);
  public boolean matches(CharSequence input) { return pattern.matcher(input).find(); }
 }; }
 public static int run() {
  Matcher first = make("ab"); Matcher second = make("xy"); Matcher alias = first;
  if (!alias.matches("zab") || alias.matches("zz")) return 1;
  if (!second.matches("xy") || second.matches("ab")) return 2;
  if (alias != first || first == second) return 3;
  return 0;
 }
 public static void main(String[] args) { int code = run(); System.out.println(code); if(code != 0) throw new AssertionError(code); }
}
