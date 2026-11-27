import java.util.ArrayList;
import java.util.List;
@SuppressWarnings({"unchecked", "rawtypes"})
public class LiveIterationOracle {
    private static List list(Object... values) {
        List result = new ArrayList();
        for (Object value : values) { result.add(value); }
        return result;
    }
    private static LiveCursor cursor(List values) { LiveCursor c = new LiveCursor(); c.values = values; return c; }
    private static LiveIterable iterable(LiveCursor c) { LiveIterable i = new LiveIterable(); i.cursor = c; return i; }
    private static LiveIterable fresh(List values) { LiveIterable i = new LiveIterable(); i.values = values; i.fresh = true; return i; }
    private static LiveIterationProbe strings(LiveIterable i) { LiveIterationProbe p = new LiveIterationProbe(); p.strings = i; return p; }
    public static void main(String[] args) {
        LiveCursor c = cursor(list("a", "bc")); LiveIterable i = iterable(c); LiveIterationProbe p = strings(i);
        System.out.println("strings=" + p.scanStrings() + ":" + p.iterableCalls + ":" + i.calls + ":" + c.hasNextCalls + ":" + c.nextCalls + ":" + p.bodyCalls);
        c = cursor(list("a", "bc")); i = iterable(c); p = strings(i);
        System.out.println("generic=" + p.genericStrings() + ":" + i.calls + ":" + c.nextCalls + ":" + p.bodyCalls);
        c = cursor(list()); i = iterable(c); p = strings(i);
        System.out.println("empty=" + p.scanStrings() + ":" + c.hasNextCalls + ":" + c.nextCalls);
        p = strings(null);
        try { p.scanStrings(); throw new AssertionError(); } catch (NullPointerException expected) { System.out.println("null-iterable=" + p.iterableCalls + ":" + p.bodyCalls); }
        i = iterable(null); p = strings(i);
        try { p.scanStrings(); throw new AssertionError(); } catch (NullPointerException expected) { System.out.println("null-iterator=" + p.iterableCalls + ":" + i.calls + ":" + p.bodyCalls); }
        c = cursor(list(null, "a")); i = iterable(c); p = strings(i);
        System.out.println("null-element=" + p.scanStrings() + ":" + p.bodyCalls + ":" + p.nulls + ":" + c.nextCalls);
        c = cursor(list("a", Integer.valueOf(1))); i = iterable(c); p = strings(i);
        try { p.scanStrings(); throw new AssertionError(); } catch (ClassCastException expected) { System.out.println("wrong-element=" + c.nextCalls + ":" + c.position + ":" + p.bodyCalls + ":" + p.sum); }
        RuntimeException failure = new IllegalStateException("retained");
        c = cursor(list("a")); c.failure = failure; c.failHasNext = true; i = iterable(c); p = strings(i);
        try { p.scanStrings(); throw new AssertionError(); } catch (RuntimeException caught) { System.out.println("has-next-throw=" + (caught == failure) + ":" + c.hasNextCalls + ":" + c.nextCalls + ":" + p.bodyCalls); }
        c = cursor(list("a")); c.failure = failure; c.failNext = true; i = iterable(c); p = strings(i);
        try { p.scanStrings(); throw new AssertionError(); } catch (RuntimeException caught) { System.out.println("next-throw=" + (caught == failure) + ":" + c.hasNextCalls + ":" + c.nextCalls + ":" + c.position + ":" + p.bodyCalls); }
        List values = list("a", "b"); i = fresh(values); p = strings(i); p.live = values; p.replacement = "long"; p.mutation = 1;
        System.out.println("live-set=" + p.scanStrings() + ":" + p.bodyCalls + ":" + i.calls + ":" + (values.get(1) == p.replacement));
        values = list("a", "b"); i = fresh(values); p = strings(i); p.live = values; p.replacement = "tail"; p.mutation = 2;
        try { p.scanStrings(); throw new AssertionError(); } catch (java.util.ConcurrentModificationException expected) { System.out.println("fail-fast=" + p.bodyCalls + ":" + p.sum + ":" + values.size()); }
        c = cursor(list("a", "bc")); i = iterable(c); p = strings(i);
        System.out.println("break=" + p.breakAfterOne() + ":" + c.hasNextCalls + ":" + c.nextCalls + ":" + p.bodyCalls);
        LiveNode n = new LiveNode(); n.value = 7;
        c = cursor(list(n, n, null)); i = iterable(c); p = new LiveIterationProbe(); p.nodes = i;
        System.out.println("nodes=" + p.scanNodes() + ":" + n.value + ":" + p.nulls + ":" + p.bodyCalls + ":" + c.nextCalls);
        c = cursor(list("text")); i = iterable(c); p = new LiveIterationProbe(); p.nodes = i;
        try { p.scanNodes(); throw new AssertionError(); } catch (ClassCastException expected) { System.out.println("wrong-node=" + c.nextCalls + ":" + c.position + ":" + p.bodyCalls); }
        c = cursor(list("text", n, null)); i = iterable(c); p = new LiveIterationProbe(); p.objects = i; p.replacement = n;
        System.out.println("objects=" + p.scanObjects() + ":" + p.bodyCalls + ":" + p.nulls + ":" + c.nextCalls);
        p = strings(fresh(list("a", "bb", "ccc"))); LiveIterable inner = fresh(list(new Object(), null)); p.objects = inner;
        System.out.println("labels=" + p.labels() + ":" + p.bodyCalls + ":" + p.innerCalls + ":" + inner.calls);
        System.out.println("array=" + p.scanArray(new String[]{"a", "bc"}));
    }
}
