import java.util.Optional;

interface RootAllocationBirthView { int get(); void set(int value); }
class RootAllocationBirthBase implements RootAllocationBirthView {
    int value;
    RootAllocationBirthBase(int value) { this.value=value; }
    public int get() { return value; }
    public void set(int next) { value=next; }
}
class RootAllocationBirthChild extends RootAllocationBirthBase {
    RootAllocationBirthChild(int value) { super(value); }
}
public class RootAllocationBirthProbe {
    static RootAllocationBirthBase child() { return new RootAllocationBirthChild(2); }
    static int nonnullable() {
        RootAllocationBirthBase value = new RootAllocationBirthBase(1);
        value = new RootAllocationBirthChild(2);
        return value.get();
    }
    static RootAllocationBirthChild rawChild(boolean clear) {
        RootAllocationBirthChild value = new RootAllocationBirthChild(5);
        if (clear) value = null;
        return value;
    }
    static Optional<RootAllocationBirthBase> optionalRoot(boolean clear) {
        Optional<RootAllocationBirthBase> value = Optional.empty();
        if (clear) value = null;
        return value;
    }
    static int run(boolean clear) {
        RootAllocationBirthBase source = new RootAllocationBirthBase(1);
        RootAllocationBirthBase alias = source;
        source.set(2);
        if (clear) source = null;
        if (source != null) source.set(3);
        return alias.get();
    }
}
