public class ConstructorTrace {
    public static int marks;
    public static int stop;
    public static RuntimeException failure;
    public static Object escaped;
    public static int step(int digit,int value) {
        marks = marks * 10 + digit;
        if (stop == digit) { throw failure; }
        return value;
    }
    public static Object ref(int digit,Object value) { step(digit,0); return value; }
}
