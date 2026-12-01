import java.util.Iterator;
import java.util.function.Supplier;
import java.util.stream.Stream;

/** SOURCE helper ABI and deferred supplier control flow, never a library adapter. */
public final class NativeStreamIteratorProbe {
    static void check(boolean value) { if (!value) throw new AssertionError(); }
    static boolean pending(Iterator<String> cursor) { return cursor.hasNext(); }
    static boolean relay(Iterator<String> cursor) { return pending(cursor); }
    static Iterator<String> acquire(Stream<String> source) { return source.iterator(); }

    static boolean caught(Supplier<String> source, IllegalStateException sentinel) {
        Iterator<String> cursor = acquire(Stream.generate(source));
        try { return relay(cursor); }
        catch (IllegalStateException actual) { return actual == sentinel; }
    }

    static final class Item {
        final int value;
        Item(int value) { this.value = value; }
    }
    static Iterator<Item> acquireItems(Stream<Item> source) { return source.iterator(); }
    static boolean pendingItems(Iterator<Item> cursor) { return cursor.hasNext(); }

    public static int run() {
        int[] calls = {0};
        Supplier<String> named = () -> {
            calls[0]++;
            return calls[0] == 1 ? "first" : "second";
        };
        Stream<String> stream = Stream.generate(named).limit(2);
        Stream<String> streamAlias = stream;
        check(calls[0] == 0 && streamAlias == stream);
        Iterator<String> cursor = acquire(streamAlias);
        Iterator<String> alias = cursor;
        check(calls[0] == 0 && alias == cursor);
        check(pending(cursor) && calls[0] == 1);
        check(relay(alias) && calls[0] == 1);
        check("first".equals(alias.next()) && calls[0] == 1);
        check("second".equals(cursor.next()) && calls[0] == 2);
        check(!relay(alias) && !pending(cursor) && calls[0] == 2);

        int[] inlineCalls = {0};
        Iterator<String> inline = Stream.generate(() -> {
            inlineCalls[0]++;
            return "inline";
        }).limit(1).iterator();
        check(inlineCalls[0] == 0);
        check(relay(inline) && inlineCalls[0] == 1);
        check("inline".equals(inline.next()) && !pending(inline) && inlineCalls[0] == 1);

        int[] failedCalls = {0};
        IllegalStateException sentinel = new IllegalStateException("supplier sentinel");
        Supplier<String> failing = () -> { failedCalls[0]++; throw sentinel; };
        check(caught(failing, sentinel) && failedCalls[0] == 1);
        check(caught(failing, sentinel) && failedCalls[0] == 2);

        Item retained = new Item(7);
        int[] itemCalls = {0};
        Supplier<Item> items = () -> { itemCalls[0]++; return retained; };
        Iterator<Item> values = acquireItems(Stream.generate(items).limit(2));
        Iterator<Item> valuesAlias = values;
        check(itemCalls[0] == 0 && valuesAlias == values);
        check(pendingItems(values) && pendingItems(valuesAlias) && itemCalls[0] == 1);
        Item first = valuesAlias.next();
        Item second = values.next();
        check(first == retained && second == retained && first == second && first.value == 7);
        check(itemCalls[0] == 2 && !pendingItems(valuesAlias) && itemCalls[0] == 2);
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
