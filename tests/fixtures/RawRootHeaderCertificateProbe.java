public class RawRootHeaderCertificateProbe {
 interface Parent { int next(); }
 interface Child extends Parent { }
 static class Root implements Parent { int state; public int next() { return ++state; } }
 static class Leaf extends Root implements Child { public int next() { return super.next() + 10; } }
 static Root choose(boolean child) { return child ? new Leaf() : new Root(); }
 static Child child() { return new Leaf(); }
 static Object erase(Child child) { return child; }
 public static int run() {
  Root root = choose(false); Root alias = root; Child child = child(); Object erased = erase(child);
  if (root.next() != 1 || child.next() != 11 || erased != child) return 1;
  if (child.next() != 12) return 2;
  if (alias.next() != 2) return 3;
  return 0;
 }
 public static void main(String[] args) { int code=run(); System.out.println(code); if(code!=0) throw new AssertionError(code); }
}
