import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.HashSet;
import java.util.Iterator;
import java.util.List;
import java.util.ListIterator;
import java.util.Set;

public class NativeUnmodifiableCollectionProbe {
    static int trace;

    static void state(UnsupportedOperationException error) {
        if (error.getMessage() != null || error.getCause() != null)
            throw new IllegalStateException("default UOE state");
        RuntimeException cause = new RuntimeException("cause");
        if (error.initCause(cause) != error || error.getCause() != cause)
            throw new IllegalStateException("default UOE cause remains initializable");
    }

    static Collection<String> receiver(Collection<String> value) {
        trace = trace * 10 + 1;
        return value;
    }
    static Collection<String> argument(Collection<String> value) {
        trace = trace * 10 + 2;
        return value;
    }
    static Collection<String> throwingArgument() {
        trace = trace * 10 + 2;
        throw new IllegalStateException("argument");
    }

    static int collection(Collection<String> view) {
        Collection<String> empty = new ArrayList<String>();
        Collection<String> absent = null;
        int size = view.size();
        if (!view.containsAll(empty)) return 34; // Read-only queries remain legal.
        try { view.add("keep"); return 1; }
        catch (UnsupportedOperationException error) { state(error); }
        try { view.add(null); return 2; }
        catch (UnsupportedOperationException error) { state(error); }
        try { view.remove("missing"); return 3; }
        catch (UnsupportedOperationException error) { state(error); }
        try { view.remove(null); return 4; }
        catch (UnsupportedOperationException error) { state(error); }
        try { view.addAll(empty); return 5; }
        catch (UnsupportedOperationException error) { state(error); }
        try { view.removeAll(empty); return 6; }
        catch (UnsupportedOperationException error) { state(error); }
        try { view.retainAll(view); return 7; }
        catch (UnsupportedOperationException error) { state(error); }
        try { view.addAll(absent); return 8; }
        catch (UnsupportedOperationException error) { state(error); }
        try { view.removeAll(absent); return 9; }
        catch (UnsupportedOperationException error) { state(error); }
        try { view.retainAll(absent); return 10; }
        catch (UnsupportedOperationException error) { state(error); }
        try { view.clear(); return 11; }
        catch (UnsupportedOperationException error) { state(error); }

        Iterator<String> cursor = view.iterator();
        try { cursor.remove(); return 15; }
        catch (UnsupportedOperationException error) { state(error); }
        if (cursor.hasNext()) {
            cursor.next();
            try { cursor.remove(); return 16; }
            catch (UnsupportedOperationException error) { state(error); }
        }
        if (view.size() != size) return 17;

        trace = 0;
        try { receiver(view).removeAll(argument(empty)); return 18; }
        catch (UnsupportedOperationException error) { state(error); }
        if (trace != 12) return 19;
        trace = 0;
        try { receiver(view).addAll(argument(null)); return 20; }
        catch (UnsupportedOperationException error) { state(error); }
        if (trace != 12) return 21;
        trace = 0;
        try { receiver(view).retainAll(throwingArgument()); return 22; }
        catch (IllegalStateException error) {
            if (!"argument".equals(error.getMessage())) return 23;
        }
        if (trace != 12) return 24;
        trace = 0;
        try { receiver(null).retainAll(throwingArgument()); return 25; }
        catch (IllegalStateException error) {
            if (!"argument".equals(error.getMessage())) return 26;
        }
        if (trace != 12) return 27;
        trace = 0;
        try { receiver(null).removeAll(argument(empty)); return 28; }
        catch (NullPointerException expected) { }
        if (trace != 12) return 29;

        if (view.size() != size) return 33;
        return 0;
    }

    static int list(List<String> view) {
        List<String> empty = new ArrayList<String>();
        try { view.add(-1, "new"); return 40; }
        catch (UnsupportedOperationException error) { state(error); }
        try { view.set(-1, "new"); return 41; }
        catch (UnsupportedOperationException error) { state(error); }
        try { view.remove(-1); return 42; }
        catch (UnsupportedOperationException error) { state(error); }
        ListIterator<String> cursor = view.listIterator();
        try { cursor.remove(); return 45; }
        catch (UnsupportedOperationException error) { state(error); }
        try { cursor.set("new"); return 46; }
        catch (UnsupportedOperationException error) { state(error); }
        try { cursor.add("new"); return 47; }
        catch (UnsupportedOperationException error) { state(error); }
        if (cursor.hasNext()) {
            cursor.next();
            try { cursor.remove(); return 48; }
            catch (UnsupportedOperationException error) { state(error); }
            try { cursor.set("new"); return 49; }
            catch (UnsupportedOperationException error) { state(error); }
        }
        return 0;
    }

    public static int run() {
        List<String> backing = new ArrayList<String>();
        backing.add("keep");
        Collection<String> collectionView = Collections.unmodifiableCollection(backing);
        List<String> listView = Collections.unmodifiableList(backing);
        Set<String> setBacking = new HashSet<String>();
        setBacking.add("keep");
        Set<String> setView = Collections.unmodifiableSet(setBacking);
        int result = collection(collectionView);
        if (result != 0) return 100 + result;
        result = collection(listView);
        if (result != 0) return 200 + result;
        result = collection(setView);
        if (result != 0) return 300 + result;
        Collection<String> emptyCollectionView = Collections.unmodifiableCollection(new ArrayList<String>());
        result = collection(emptyCollectionView);
        if (result != 0) return 400 + result;
        Set<String> emptySetView = Collections.unmodifiableSet(new HashSet<String>());
        result = collection(emptySetView);
        if (result != 0) return 500 + result;
        List<String> emptyListView = Collections.unmodifiableList(new ArrayList<String>());
        result = collection(emptyListView);
        if (result != 0) return 600 + result;
        result = list(listView);
        if (result != 0) return 700 + result;
        List<String> anotherEmptyListView = Collections.unmodifiableList(new ArrayList<String>());
        result = list(anotherEmptyListView);
        if (result != 0) return 800 + result;

        // The views remain live, and mutable/fixed-size controls still use
        // their own policy instead of the unmodifiable wrapper's rejection.
        backing.add("later");
        if (collectionView.size() != 2 || listView.size() != 2 || setView.size() != 1)
            return 901;
        if (backing.remove("absent") || backing.addAll(new ArrayList<String>())) return 902;
        Iterator<String> writable = backing.iterator();
        try { writable.remove(); return 905; }
        catch (IllegalStateException expected) { }
        writable.next();
        writable.remove();
        if (backing.size() != 1 || !"later".equals(backing.get(0))) return 906;
        List<String> fixed = Arrays.asList("left", "right");
        if (!"left".equals(fixed.set(0, "changed"))) return 907;
        if (fixed.addAll(new ArrayList<String>()) || fixed.remove("absent")) return 908;
        try { fixed.add("new"); return 910; }
        catch (UnsupportedOperationException error) { state(error); }
        if (!"changed".equals(fixed.get(0)) || fixed.size() != 2) return 911;
        return 0;
    }

    public static void main(String[] args) {
        int observed = run();
        if (observed != 0) throw new IllegalStateException("contract " + observed);
        System.out.println(0);
    }
}
