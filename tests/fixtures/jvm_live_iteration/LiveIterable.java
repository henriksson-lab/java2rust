import java.util.Iterator;
import java.util.List;
@SuppressWarnings("rawtypes")
public class LiveIterable implements Iterable {
    public Iterator cursor;
    public List values;
    public boolean fresh;
    public int calls;
    public Iterator iterator() {
        calls = calls + 1;
        if (fresh) { return values.iterator(); }
        return cursor;
    }
}
