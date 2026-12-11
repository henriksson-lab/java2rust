import htsjdk.samtools.util.IterableAdapter;
import java.util.Iterator;

public final class IterableAdapterInterfaceBridge {
    public static Iterable<String> view(IterableAdapter<String> adapter) {
        return adapter;
    }

    public static Iterator<String> invoke(Iterable<String> view) {
        return view.iterator();
    }

    public static Iterator<String> invokeAdapter(IterableAdapter<String> adapter) {
        return invoke(view(adapter));
    }

    public static int count(Iterable<String> view) {
        int result = 0;
        for (String item : view) result += item == null ? 2 : 1;
        return result;
    }

    public static int countAdapter(IterableAdapter<String> adapter) {
        return count(view(adapter));
    }
}
