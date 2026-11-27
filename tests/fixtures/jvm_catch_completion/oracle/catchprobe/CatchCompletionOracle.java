package catchprobe;

import java.util.ArrayList;
import java.util.List;

public class CatchCompletionOracle {
    public static void main(String[] args) throws Throwable {
        CatchProbe probe = new CatchProbe();
        RuntimeException argument = new IllegalArgumentException("argument");
        RuntimeException state = new IllegalStateException("state");
        RuntimeException runtime = new RuntimeException("runtime");
        probe.failure = argument;
        System.out.println("flow-normal=" + probe.flow(0) + ":" + probe.marks);
        System.out.println("flow-return=" + probe.flow(1) + ":" + probe.marks);
        System.out.println("flow-subtype=" + probe.flow(2) + ":" + probe.marks);
        probe.failure = runtime;
        System.out.println("flow-runtime=" + probe.flow(2) + ":" + probe.marks);
        probe.failure = argument;
        System.out.println("multi-argument=" + probe.multi());
        probe.failure = state;
        System.out.println("multi-state=" + probe.multi());
        probe.failure = runtime;
        System.out.println("multi-runtime=" + probe.multi());
        System.out.println("nested-normal=" + probe.nested(0));
        probe.failure = argument;
        System.out.println("nested-inner=" + probe.nested(1));
        probe.failure = runtime;
        System.out.println("nested-outer=" + probe.nested(1));
        try { probe.rethrow(); throw new AssertionError(); }
        catch (RuntimeException error) { System.out.println("rethrow=" + (error == runtime)); }
        try { probe.wrap(); throw new AssertionError(); }
        catch (UnsupportedOperationException error) { System.out.println("wrap=" + (error.getCause() == runtime)); }
        probe.failure = argument;
        probe.secondary = state;
        try { probe.catchThrows(); throw new AssertionError(); }
        catch (RuntimeException error) { System.out.println("catch-throws=" + (error == state) + ":" + probe.marks); }
        System.out.println("exception=" + probe.classify(runtime));
        Error failure = new AssertionError("error");
        try { probe.classify(failure); throw new AssertionError(); }
        catch (Error error) { System.out.println("error=" + (error == failure)); }
        probe.failure = null;
        System.out.println("throw-null=" + probe.nullCase());
        Object shared = new Object();
        List<Object> values = new ArrayList<>();
        values.add(shared);
        CloneChild source = new CloneChild(shared, values, 7, 77);
        CloneBase copy = source.copy();
        System.out.println("clone=" + (source != copy) + ":" + (source.getClass() == copy.getClass()) + ":" + CloneBase.births + ":" + (copy.shared == shared) + ":" + (copy.values == values) + ":" + copy.number + ":" + ((CloneChild) copy).child);
        copy.number = 9;
        copy.values.add(null);
        System.out.println("clone-mutation=" + source.number + ":" + copy.number + ":" + source.values.size() + ":" + copy.values.size());
        NonCloneableProbe noncloneable = new NonCloneableProbe();
        try { noncloneable.copy(); throw new AssertionError(); }
        catch (UnsupportedOperationException error) { System.out.println("noncloneable=" + error.getCause().getClass().getName() + ":" + (error.getCause() == noncloneable.caught)); }
        probe.marks = 0;
        String[] samples = {"1.25", "NaN", "Infinity", "0x1.8p1", " 2.0 ", "bad", null};
        for (int index = 0; index < samples.length; index++) {
            String outcome = "ok";
            try { probe.discardDouble(samples[index]); }
            catch (RuntimeException error) { outcome = error.getClass().getName(); }
            System.out.println("double-" + index + "=" + outcome + ":" + probe.marks);
        }
        probe.failure = runtime;
        System.out.println("slot-collision=" + probe.slotCollision());
        System.out.println("uninitialized-catch=" + probe.uninitialized(0));
        System.out.println("uninitialized-normal=" + probe.uninitialized(1));
        CloneBase copiedValues = source.copyValues();
        System.out.println("copy-values=" + (source != copiedValues) + ":" + (source.getClass() == copiedValues.getClass()) + ":" + CloneBase.births + ":" + (copiedValues.shared == shared) + ":" + (copiedValues.values != values) + ":" + (copiedValues.values.get(0) == shared));
        copiedValues.values.add(shared);
        System.out.println("copy-values-mutation=" + source.values.size() + ":" + copiedValues.values.size());
    }
}
