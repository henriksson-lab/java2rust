public class AnonymousNamedFieldGetterSyncProbe {
 interface View { int code(); }
 static class Concrete implements View { public int code() { return 7; } }
 static class Base {
  View view; String text;
  Base(View view, String text) { this.view = view; this.text = text; }
  public View getView() { return view; }
  public String getText() { return text; }
  public int tag() { return 0; }
 }
 static Base shared;
 static Base make(View view, String text) { return new Base(view, text) { public int tag() { return 9; } }; }
 public static int run() {
  View view = new Concrete(); Base first = make(view,"yes"); Base second = make(null,null); shared = first; Base alias = shared;
  if (alias.getView() != view || alias.getView().code() != 7 || alias.tag() != 9) return 1;
  if (!alias.getText().equals("yes")) return 2;
  if (second.getView() != null || second.getText() != null) return 3;
  return 0;
 }
 public static void main(String[] args) { int code = run(); System.out.println(code); if(code != 0) throw new AssertionError(code); }
}
