import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

public class NativeStringListEqualsProbe {
    static final List<String> values = new ArrayList<>();
    static int events;
    static final IllegalStateException sentinel = new IllegalStateException("list-rhs");
    static List<String> get() { return values; }
    static List<String> left(boolean missing) {
        events = events * 10 + 1;
        return missing ? null : get();
    }
    static List<String> right(boolean fail) {
        events = events * 10 + 2;
        if (fail) throw sentinel;
        return Arrays.asList(new String("after"), null);
    }
    static List<String> mutateRight() {
        events = events * 10 + 2;
        values.set(0, new String("after"));
        return Arrays.asList(new String("after"), null);
    }
    static List<String> retainedRight() {
        List<String> result = new ArrayList<>();
        result.add(new String("after"));
        result.add(null);
        return result;
    }
    static boolean compare() { return get().equals(Arrays.asList(new String("tail"), null)); }
    static boolean negated(List<String> other) { return !get().equals(other); }
    static void check(boolean valid) { if (!valid) throw new AssertionError(); }

    public static int run() {
        String original = new String("tail");
        values.clear(); values.add(original); values.add(null);
        check(compare());
        List<String> fresh = Arrays.asList(new String("tail"), null);
        check(get().equals(fresh));
        check(get() != fresh && get() == get());
        check(get().get(0) == original);
        check(!get().equals(Arrays.asList("tail")));
        check(!get().equals(Arrays.asList(null, "tail")));
        check(!get().equals(Arrays.asList("different", null)));
        check(!get().equals(null));
        check(!negated(fresh));
        Boolean boxed = get().equals(fresh);
        check(boxed.booleanValue());

        String[] array = new String[] { new String("tail"), null };
        List<String> backed = Arrays.asList(array);
        check(get().equals(backed));
        array[0] = new String("changed");
        check(!get().equals(backed));
        values.set(0, new String("changed"));
        check(get().equals(backed));
        array[1] = "last";
        check(!get().equals(backed));
        array[1] = null;
        check(get().equals(backed));

        values.set(0, new String("before"));
        events = 0;
        check(left(false).equals(mutateRight()));
        check(events == 12);
        check(get().equals(retainedRight()));
        events = 0;
        boolean nullReceiver = false;
        try { left(true).equals(right(false)); }
        catch (NullPointerException error) { nullReceiver = true; }
        check(nullReceiver && events == 12);
        events = 0;
        boolean sameFailure = false;
        try { left(true).equals(right(true)); }
        catch (IllegalStateException error) { sameFailure = error == sentinel; }
        check(sameFailure && events == 12);

        List<String> absent = retainedRight();
        absent = null;
        check(!get().equals(absent));
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
