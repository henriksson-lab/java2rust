public class PrimitiveArrayCastAssignmentProbe {
    static int evaluations;
    static Object held;

    static Object sourceOnce() { evaluations++; return held; }

    static Object recover(Object input) {
        byte[] bytes = null;
        try {
            bytes = (byte[]) input;
        } catch (ClassCastException failure) {
            throw failure;
        }
        if (input == null) return bytes;
        return bytes;
    }

    static Object recoverCall() {
        byte[] bytes = null;
        try {
            bytes = (byte[]) sourceOnce();
        } catch (ClassCastException failure) {
            throw failure;
        }
        return bytes;
    }

    public static int run() {
        byte[] original = new byte[] { 3, 4 };
        byte[] alias = (byte[]) recover(original);
        alias[1] = 7;
        if (alias != original || original[1] != 7) return 1;
        if (recover(null) != null) return 2;
        try {
            recover(new char[0]);
            return 3;
        } catch (ClassCastException expected) { }
        Object retained = original;
        recover(retained);
        if (retained != original) return 4;
        held = original;
        evaluations = 0;
        if (recoverCall() != original || evaluations != 1) return 5;
        return 0;
    }

    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(0);
    }
}
