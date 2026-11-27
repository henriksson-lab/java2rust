import java.util.AbstractCollection;
import java.util.Iterator;
public class ThrowingCollection extends AbstractCollection<String> {
    public int sizeCalls, iteratorCalls;
    public RuntimeException failure;
    public int size() { sizeCalls = sizeCalls + 1; return 1; }
    public Iterator<String> iterator() { iteratorCalls = iteratorCalls + 1; throw failure; }
}
