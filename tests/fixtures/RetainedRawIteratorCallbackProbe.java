import java.util.ArrayList;
import java.util.Collection;
import java.util.Iterator;
import java.util.List;

public final class RetainedRawIteratorCallbackProbe {
    public interface Operation {
        Object run(Object value);
    }

    public static List both(Collection input, Operation callback) {
        List result = new ArrayList();
        Iterator cursor = input.iterator();
        result.add(callback.run(cursor.next()));
        Object value = cursor.next();
        result.add(callback.run(value));
        return result;
    }

    static int overload(Object value) { return 1; }
    static int overload(String value) { return 2; }

    public static int rawOverload(Collection input) {
        Iterator cursor = input.iterator();
        return overload(cursor.next());
    }

    public static int typedOverload(List<String> input) {
        Iterator<String> cursor = input.iterator();
        return overload(cursor.next());
    }

    public static void main(String[] args) {
        Object token = new Object();
        List<Object> input = new ArrayList<>();
        input.add(token);
        input.add(null);
        List result = RetainedRawIteratorCallbackProbe.both(input, value -> value);
        System.out.println((result != input) + "|" + (result.get(0) == token) + "|" + (result.get(1) == null));
        List<String> words = new ArrayList<>();
        words.add("x");
        System.out.println(RetainedRawIteratorCallbackProbe.rawOverload(input) + "|" +
                RetainedRawIteratorCallbackProbe.typedOverload(words));
        try {
            RetainedRawIteratorCallbackProbe.both(new ArrayList<>(), null);
        } catch (java.util.NoSuchElementException expected) {
            System.out.println("cursor-error-first");
        }
        try {
            RetainedRawIteratorCallbackProbe.both(input, null);
        } catch (NullPointerException expected) {
            System.out.println("callback-null");
        }
    }
}
