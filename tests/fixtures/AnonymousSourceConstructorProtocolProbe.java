public class AnonymousSourceConstructorProtocolProbe {
 interface View { int code(); }
 static class Concrete implements View { public int code() { return 7; } }
 static int trace;
 static int qualifiers;
 static int step(int value) { trace = trace * 10 + value; return value; }
 static class Base {
  View view; String text; int mark; int namespace;
  Base(int mark) { this.mark = mark; }
  Base(String text) { this.text = text; this.mark = 8; }
  Base(View view, String text, int... marks) {
   this.view = view; this.text = text;
   for (int value : marks) mark += value;
  }
  Base(boolean fail) { if (fail) throw new IllegalArgumentException("failed"); mark = 6; }
  public int tag() { return 0; }
  public int mark() { return mark; }
  public int namespace() { return mark + 100; }
  public int __java_field_namespace() { return mark + 200; }
  public View view() { return view; }
  public String text() { return text; }
 }
 static Base integer(int value) { return new Base(value) { public int tag() { return 1; } }; }
 static Base string(String value) { return new Base(value) { public int tag() { return 2; } }; }
 static Base packed(View view, String text) { return new Base(view, text, step(1), step(2)) { public int tag() { return 3; } }; }
 static Base explicit(View view) { return new Base(view, null, new int[]{4,5}) { public int tag() { return 4; } }; }
 static int failed() {
  try { Base value = new Base(true) { int initialized = step(9); public int tag() { return initialized; } }; return value.tag(); }
  catch (IllegalArgumentException expected) { return 5; }
 }
 int id;
 class Inner {
  int value;
  Inner(int value) { this.value = value; }
  public int read() { return id + value; }
  public int tag() { return 0; }
 }
 class UnusedInner {
  int value;
  UnusedInner(int value) { this.value = value; }
  public int read() { return value; }
  public int tag() { return 0; }
 }
 static AnonymousSourceConstructorProtocolProbe outer;
 static AnonymousSourceConstructorProtocolProbe pick(boolean missing) { qualifiers++; return missing ? null : outer; }
 static Inner retained(AnonymousSourceConstructorProtocolProbe value) { return value.new Inner(step(3)) { public int tag() { return 7; } }; }
 static int nullable(boolean missing) {
  try { Inner value = pick(missing).new Inner(step(4)) { public int tag() { return 8; } }; return value.read(); }
  catch (NullPointerException expected) { return -1; }
 }
 static int unused(boolean missing) {
  try { UnusedInner value = pick(missing).new UnusedInner(step(5)) { public int tag() { return 9; } }; return value.read(); }
  catch (NullPointerException expected) { return -1; }
 }
 public static int run() {
  if (integer(4).mark() != 4 || integer(4).tag() != 1) return 1;
  Base word = string("word"); if (word.mark() != 8 || !word.text().equals("word")) return 2;
  View view = new Concrete(); trace = 0; Base pack = packed(view,"yes");
  if (trace != 12 || pack.mark() != 3 || pack.view() != view || pack.tag() != 3) return 3;
  Base array = explicit(view); if (array.mark() != 9 || array.view() != view || array.text() != null) return 4;
  trace = 0; if (failed() != 5 || trace != 0) return 5;
  outer = new AnonymousSourceConstructorProtocolProbe(); outer.id = 10; trace = 0;
  Inner value = retained(outer); if (trace != 3 || value.read() != 13 || value.tag() != 7) return 6;
  outer.id = 20; if (value.read() != 23) return 7;
  trace = 0; qualifiers = 0; if (nullable(true) != -1 || trace != 0 || qualifiers != 1) return 8;
  if (nullable(false) != 24 || trace != 4 || qualifiers != 2) return 9;
  trace = 0; qualifiers = 0; if (unused(true) != -1 || trace != 0 || qualifiers != 1) return 10;
  if (unused(false) != 5 || trace != 5 || qualifiers != 2) return 11;
  Base names = integer(4);
  if (names.namespace != 0 || names.namespace() != 104 || names.__java_field_namespace() != 204) return 12;
  return 0;
 }
 public static void main(String[] args) { int code = run(); System.out.println(code); if (code != 0) throw new AssertionError(code); }
}
