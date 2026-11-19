import java.util.ArrayList;
import java.util.List;

public class SourceObjectCloneProbe implements java.lang.Cloneable {
    interface ValueSource<T> {
        T read();
    }

    static final class Child {
        int value;
    }

    static final class Stateful implements ValueSource<Child> {
        int calls;
        Child value;

        Stateful(Child value) {
            this.value = value;
        }

        public Child read() {
            calls++;
            return value;
        }
    }

    static int constructors;
    static int clones;
    static int arguments;
    int scalar;
    Child child = new Child();
    List<Object> retained = new ArrayList<>();
    Object[] array = new Object[1];
    List<Object> values = new ArrayList<>();
    ValueSource<Child> converter;
    String label = "stable";
    Class<?> type = Child.class;

    SourceObjectCloneProbe() {
        constructors++;
    }

    public Object clone() {
        clones++;
        try {
            final SourceObjectCloneProbe copy = (SourceObjectCloneProbe) super.clone();
            copy.values = new ArrayList<>(values);
            return copy;
        } catch (CloneNotSupportedException ex) {
            throw new UnsupportedOperationException(ex);
        }
    }

    SourceObjectCloneProbe typedCopy() throws CloneNotSupportedException {
        return (SourceObjectCloneProbe) super.clone();
    }

    Object unrelatedCast() throws CloneNotSupportedException {
        return (Child) super.clone();
    }

    static void take(Object value) {
        arguments++;
        if (value == null) {
            throw new AssertionError("clone argument was null");
        }
    }

    public static int run() throws CloneNotSupportedException {
        constructors = 0;
        clones = 0;
        arguments = 0;
        SourceObjectCloneProbe original = new SourceObjectCloneProbe();
        SourceObjectCloneProbe alias = original;
        alias.scalar = 7;
        original.child.value = 11;
        original.retained.add(original.child);
        original.array[0] = original.child;
        original.values.add(original.child);
        Stateful state = new Stateful(original.child);
        original.converter = state;

        SourceObjectCloneProbe copy = (SourceObjectCloneProbe) alias.clone();
        Object direct = original.clone();
        SourceObjectCloneProbe second = (SourceObjectCloneProbe) direct;
        if (original == copy || original == second || copy == second) return 1;
        if (constructors != 1 || clones != 2) return 2;
        if (copy.scalar != 7 || second.scalar != 7) return 3;
        copy.scalar = 19;
        if (original.scalar != 7 || alias.scalar != 7) return 4;
        if (copy.child != original.child || second.child != original.child) return 5;
        if (copy.retained != original.retained || copy.array != original.array) return 6;
        if (copy.label != original.label || copy.type != original.type) return 7;
        if (copy.converter != original.converter || second.converter != original.converter) return 8;
        if (state.calls != 0) return 9;
        if (copy.converter.read() != original.child || original.converter.read() != original.child) return 10;
        if (state.calls != 2) return 11;

        copy.child.value = 23;
        if (original.child.value != 23 || alias.child.value != 23) return 12;
        copy.retained.add(second);
        if (original.retained.size() != 2 || alias.retained.size() != 2) return 13;
        if (copy.retained.get(0) != original.child) return 14;
        copy.array[0] = second;
        if (original.array[0] != second || alias.array[0] != second) return 15;

        if (copy.values == original.values || second.values == original.values || copy.values == second.values) return 16;
        if (copy.values.get(0) != original.values.get(0) || copy.values.get(0) != original.child) return 17;
        copy.values.add(copy.child);
        if (copy.values.size() != 2 || original.values.size() != 1 || second.values.size() != 1) return 18;

        SourceObjectCloneProbe typed = original.typedCopy();
        if (typed == original || typed == copy || typed == second) return 19;
        if (typed.values != original.values || typed.child != original.child || typed.array != original.array) return 20;
        if (typed.converter != original.converter || state.calls != 2) return 21;
        int before = clones;
        take(original.clone());
        if (arguments != 1 || clones != before + 1) return 22;
        before = clones;
        original.clone();
        if (clones != before + 1 || constructors != 1 || state.calls != 2) return 23;
        try {
            original.unrelatedCast();
            return 24;
        } catch (ClassCastException expected) {
            if (original.child != alias.child) return 25;
        }
        return 0;
    }

    public static void main(String[] args) throws CloneNotSupportedException {
        System.out.println(run());
    }
}
