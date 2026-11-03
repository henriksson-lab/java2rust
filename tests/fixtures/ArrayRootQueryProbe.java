import java.io.File;
import java.net.URL;

public class ArrayRootQueryProbe {
    interface Flag {}
    static Object[] root;
    static int effects;
    static int observed;
    static int measure(Object[] array, int extra) {
        return array == null ? extra : array.length + extra;
    }
    static int required(Object[] array) { return array.length; }
    static Object[] read() { effects = effects * 10 + 1; return root; }
    static int rebind() { effects = effects * 10 + 2; root = new Object[7]; return 3; }
    static int mutate() { effects = effects * 10 + 2; root[0] = "changed"; return 4; }
    static int fail() { effects = effects * 10 + 2; throw new IllegalStateException(); }
    static int files(File[] array) { return measure(array, 0); }
    static int urls(URL[] array) { return measure(array, 0); }
    static int flags(Flag[] array) { return measure(array, 0); }
    static void check(boolean value, int code) { if (!value) throw new AssertionError(code); }
    public static void main(String[] args) {
        check(files(new File[2]) == 2, 1);
        check(urls(new URL[3]) == 3, 2);
        check(flags(new Flag[4]) == 4, 3);
        check(files(null) == 0, 4);
        check(measure(new String[] {"a", null}, 5) == 7, 5);
        root = new Object[2]; effects = 0;
        check(measure(read(), rebind()) == 5, 6);
        check(root.length == 7 && effects == 12, 7);
        root = new Object[2]; effects = 0;
        check(measure(read(), mutate()) == 6, 8);
        check(root[0] == "changed" && effects == 12, 9);
        root = null; effects = 0;
        check(measure(read(), rebind()) == 3 && effects == 12, 10);
        root = null; effects = 0;
        try { measure(read(), fail()); throw new AssertionError(11); }
        catch (IllegalStateException expected) { check(effects == 12, 12); }
        try { required(null); throw new AssertionError(13); }
        catch (NullPointerException expected) { observed = 1; }
        check(observed == 1, 14);
        int[][] rectangular = new int[2][3];
        check(measure(rectangular, 0) == 2, 15);
        check(measure(new Object[0], 2) == 2, 16);
        System.out.println("0");
    }
}
