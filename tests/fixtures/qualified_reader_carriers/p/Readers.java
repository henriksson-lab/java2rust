package p;
import static p.Constants.VALUE;
public class Readers {
 static class Plain { int value=VALUE; }
 static class Native extends java.io.BufferedReader { int value=VALUE; Native(java.io.Reader reader) { super(reader); } }
 public static int run() { return new Plain().value + new Native(new java.io.StringReader("")).value; }
 public static void main(String[] args) { System.out.println(run()); }
}
