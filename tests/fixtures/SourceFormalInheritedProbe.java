interface InheritedSource { long draw(); long peek(); }
interface GenericFactory<T> { T make(T value); }
interface FinalFactory extends GenericFactory<InheritedSource> {}
final class TopCounter implements InheritedSource, FinalFactory {
    long state;
    int same;
    TopCounter(long value) { state = value; }
    public long draw() { return ++state; }
    public long peek() { return state; }
    public InheritedSource make(InheritedSource value) {
        if (value == this) same++;
        return new TopCounter(value.draw());
    }
}
public class SourceFormalInheritedProbe {
    public static int run() {
        TopCounter counter = new TopCounter(10);
        FinalFactory factory = counter;
        InheritedSource alias = counter;
        InheritedSource child = factory.make(alias);
        if (counter.state != 11 || counter.same != 1 || child.draw() != 12) return 1;
        try { factory.make(null); return 2; } catch (NullPointerException expected) {}
        if (counter.state != 11 || counter.same != 1 || alias.peek() != 11) return 3;
        if (alias.draw() != 12) return 4;
        return 0;
    }
    public static void main(String[] args) {
        if (run() != 0) throw new AssertionError();
        System.out.println(0);
    }
}
