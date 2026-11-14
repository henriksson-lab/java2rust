package p;
import static p.Constants.VALUE;
public class ParamScope {
 static class Holder {
   int value=VALUE;
   int arg;
   Holder(int VALUE, int p) { arg=VALUE+p; }
 }
 public static int run() { Holder h=new Holder(99,41); return h.value == -2 && h.arg == 140 ? 0 : 1; }
 public static void main(String[] args) { System.out.println(run()); }
}
