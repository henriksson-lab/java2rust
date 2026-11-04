import java.util.Arrays;
public class TypedLeafArrayHeaderIdentityProbe {
  static void show(String name, String value, String literal) { System.out.println(name + ":" + (value == literal)); }
  public static void main(String[] args) {
    String[] emptyStrings = new String[0];
    show("String-null", Arrays.toString((String[])null), "null");
    show("String-empty", Arrays.toString(emptyStrings), "[]");
    show("boolean-null", Arrays.toString((boolean[])null), "null");
    show("boolean-empty", Arrays.toString(new boolean[0]), "[]");
    show("byte-null", Arrays.toString((byte[])null), "null");
    show("byte-empty", Arrays.toString(new byte[0]), "[]");
    show("short-null", Arrays.toString((short[])null), "null");
    show("short-empty", Arrays.toString(new short[0]), "[]");
    show("char-null", Arrays.toString((char[])null), "null");
    show("char-empty", Arrays.toString(new char[0]), "[]");
    show("int-null", Arrays.toString((int[])null), "null");
    show("int-empty", Arrays.toString(new int[0]), "[]");
    show("long-null", Arrays.toString((long[])null), "null");
    show("long-empty", Arrays.toString(new long[0]), "[]");
    show("float-null", Arrays.toString((float[])null), "null");
    show("float-empty", Arrays.toString(new float[0]), "[]");
    show("double-null", Arrays.toString((double[])null), "null");
    show("double-empty", Arrays.toString(new double[0]), "[]");
  }
}
