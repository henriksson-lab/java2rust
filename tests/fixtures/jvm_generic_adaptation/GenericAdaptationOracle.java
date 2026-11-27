import java.util.*;
@SuppressWarnings({"rawtypes","unchecked"})
public class GenericAdaptationOracle {
    private static List list(Object... values) { List result = new ArrayList(); for (Object value : values) { result.add(value); } return result; }
    public static void main(String[] args) {
        GenericAdaptationProbe p = new GenericAdaptationProbe();
        String text = new String("alpha"); List<String> input = list(text,null);
        List<String> copied = p.strings(input);
        System.out.println("strings=" + (copied != input) + ":" + (copied.get(0) == text) + ":" + (copied.get(1) == null) + ":" + copied.size());
        input.clear(); System.out.println("copy-independent=" + copied.size());
        SourceItem item = new SourceItem(); item.value = 7; List<SourceItem> items = list(item,item,null);
        List<SourceItem> itemCopy = p.items(items); item.value = 33;
        System.out.println("items=" + (itemCopy != items) + ":" + (itemCopy.get(0) == item) + ":" + (itemCopy.get(1) == item) + ":" + itemCopy.get(0).value + ":" + (itemCopy.get(2) == null));
        Set<SourceItem> unique = p.unique(items); System.out.println("unique=" + unique.size() + ":" + unique.contains(item) + ":" + unique.contains(null) + ":" + (unique != p.unique(items)));
        Integer wrong = Integer.valueOf(7); List<?> any = list(wrong,text,null); List<?> captured = p.capture(any);
        System.out.println("capture=" + (captured != any) + ":" + (captured.get(0) == wrong) + ":" + (captured.get(1) == text) + ":" + (captured.get(2) == null));
        List<String> target = list(text); List<String> source = list(text,null);
        System.out.println("append=" + p.append(target,source) + ":" + (target.get(1) == text) + ":" + (target.get(2) == null));
        Collection<SourceItem> view = p.view(items); items.add(item);
        System.out.println("view-live=" + view.size() + ":" + view.contains(item));
        try { view.clear(); throw new AssertionError(); } catch (UnsupportedOperationException expected) { System.out.println("view-readonly=true"); }
        GenericSink sink = p.sink(source); System.out.println("sink=" + (sink.values() == source) + ":" + (p.sinkFirst(sink) == text));
        System.out.println("sink-null=" + (p.sink(null).values() == null));
        Map<Class<?>,GenericFace<?,? extends Throwable>> one = p.nested(),two = p.nested();
        System.out.println("nested=" + one.isEmpty() + ":" + (one != two));
        HashMap<Class<?>,GenericFace<?,? extends Throwable>> map = new HashMap<>();map.put(String.class,null);
        System.out.println("forward=" + (p.forward(map) == map) + ":" + p.forward(map).containsKey(String.class));
        List<String> dirty = list(wrong); List<String> dirtyCopy = p.strings(dirty);
        System.out.println("dirty-copy=" + (((List)dirtyCopy).get(0) == wrong));
        try { p.first(dirtyCopy); throw new AssertionError(); } catch (ClassCastException expected) { System.out.println("dirty-read=java.lang.ClassCastException"); }
        System.out.println("ordered=" + p.ordered(source) + ":" + p.marks);
        p.marks = 0;
        try { p.ordered(null); throw new AssertionError(); } catch (NullPointerException expected) { System.out.println("ordered-null=" + p.marks); }
        ThrowingCollection throwing = new ThrowingCollection();RuntimeException failure = new IllegalStateException("retained");throwing.failure = failure;
        try { p.ordered(throwing); throw new AssertionError(); } catch (RuntimeException caught) { System.out.println("ordered-throw=" + (caught == failure) + ":" + p.marks + ":" + throwing.sizeCalls + ":" + throwing.iteratorCalls); }
        List<String> changedTarget = list();
        System.out.println("changed=" + p.changed(changedTarget,list(text)));
        System.out.println("changed-empty=" + p.changed(changedTarget,list()));
        List<String> orderedTarget = list(text); p.marks = 0;
        System.out.println("discard-ordered=" + p.discardOrdered(orderedTarget,list(text)) + ":" + orderedTarget.size() + ":" + (orderedTarget.get(1) == text));
        p.marks = 0;
        try { p.discardOrdered(null,list(text)); throw new AssertionError(); } catch (NullPointerException expected) { System.out.println("discard-null-receiver=" + p.marks); }
        p.marks = 0;
        try { p.discardOrdered(orderedTarget,null); throw new AssertionError(); } catch (NullPointerException expected) { System.out.println("discard-null-source=" + p.marks); }
    }
}
