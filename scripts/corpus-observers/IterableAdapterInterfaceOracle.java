import htsjdk.samtools.util.IterableAdapter;
import java.util.Collections;
import java.util.ConcurrentModificationException;
import java.util.Iterator;
import java.util.NoSuchElementException;

public final class IterableAdapterInterfaceOracle {
    private static final class Backing implements Iterator<String> {
        final String item = new String("retained");
        final StringBuilder trace = new StringBuilder();
        boolean consumed;

        public boolean hasNext() {
            trace.append('H');
            return !consumed;
        }

        public String next() {
            trace.append('N');
            if (consumed) throw new NoSuchElementException("consumed");
            consumed = true;
            return item;
        }
    }

    private static void mixed(String name, boolean interfaceFirst, Backing backing) {
        IterableAdapter<String> adapter = new IterableAdapter<>(backing);
        Iterable<String> view = IterableAdapterInterfaceBridge.view(adapter);
        Iterable<String> otherView = IterableAdapterInterfaceBridge.view(adapter);
        Iterator<String> cursor = interfaceFirst
            ? IterableAdapterInterfaceBridge.invokeAdapter(adapter) : adapter.iterator();
        String before = backing == null ? "-" : backing.trace.toString();
        System.out.println(name + "-first|" + (view == adapter) + "|" + (view == otherView)
            + "|" + (cursor == backing) + "|" + (cursor == null) + "|" + before);
        try {
            if (interfaceFirst) adapter.iterator();
            else IterableAdapterInterfaceBridge.invoke(otherView);
            throw new AssertionError("aliased adapter granted a second retrieval");
        } catch (ConcurrentModificationException ex) {
            System.out.println(name + "-repeat|" + ex.getClass().getName() + "|" + ex.getMessage()
                + "|" + (backing == null ? "-" : backing.trace.toString()));
        }
        if (backing != null) {
            boolean has = cursor.hasNext();
            boolean same = cursor.next() == backing.item;
            boolean shared = !backing.hasNext();
            System.out.println(name + "-cursor|" + has + "|" + same + "|" + shared + "|" + backing.trace);
        }
    }

    public static void main(String[] args) {
        mixed("concrete-then-interface", false, new Backing());
        mixed("interface-then-concrete", true, new Backing());
        mixed("null-concrete-then-interface", false, null);
        mixed("null-interface-then-concrete", true, null);

        Iterator<String> nullItemSource = Collections.singletonList((String) null).iterator();
        Iterator<String> nullItem = IterableAdapterInterfaceBridge.invokeAdapter(new IterableAdapter<>(nullItemSource));
        System.out.println("present-cursor-null-item|" + (nullItem == nullItemSource) + "|"
            + nullItem.hasNext() + "|" + (nullItem.next() == null) + "|" + !nullItem.hasNext());

        int presentCount = IterableAdapterInterfaceBridge.countAdapter(new IterableAdapter<>(new Backing()));
        int absentCount = IterableAdapterInterfaceBridge.countAdapter(new IterableAdapter<>(
            Collections.singletonList((String) null).iterator()));
        System.out.println("foreach-items|" + presentCount + "|" + absentCount);

        IterableAdapter<String> adapter = new IterableAdapter<>(null);
        Iterable<String> view = IterableAdapterInterfaceBridge.view(adapter);
        try {
            IterableAdapterInterfaceBridge.count(view);
            throw new AssertionError("null cursor silently finished");
        } catch (NullPointerException ex) {
            System.out.println("null-foreach|" + ex.getClass().getName());
        }
        try {
            adapter.iterator();
            throw new AssertionError("foreach did not reach the one-use gate");
        } catch (ConcurrentModificationException ex) {
            System.out.println("null-foreach-repeat|" + ex.getClass().getName() + "|" + ex.getMessage());
        }
    }
}
