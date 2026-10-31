public class NativeFunctionalOracle {
    static void check(int actual, int expected) {
        if (actual != expected) throw new AssertionError(actual + " != " + expected);
    }
    public static void main(String[] args) {
        check(NativeFunctionalObjects.sampled(), 345);
        check(NativeFunctionalObjects.sampledInherited(), 8);
        check(NativeFunctionalObjects.compared(), 1);
        check(NativeFunctionalObjects.fieldConversion(), 1);
        check(NativeFunctionalObjects.replacedField(), 9);
        check(NativeFunctionalObjects.throughField(), 9);
        if (!NativeFunctionalObjects.joined().equals("firstsecond")) throw new AssertionError("joined");
        check(NativeFunctionalObjects.nullable(false), -1);
        check(NativeFunctionalObjects.nullable(true), 5);
        check(NativeFunctionalObjects.nullSource(), 1);
        check(NativeFunctionalObjects.sharedObject(), 78);
        check(NativeFunctionalObjects.caught(), 9);
        System.out.println(0);
    }
}
