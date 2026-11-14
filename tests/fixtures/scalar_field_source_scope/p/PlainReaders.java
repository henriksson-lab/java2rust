package p;
import static p.Constants.VALUE;
public class PlainReaders {
    static class Plain { int value = VALUE; }
    public static int run() { return new Plain().value; }
    public static void main(String[] args) { System.out.println(run()); }
}
