package htsjdk.samtools.util;

import htsjdk.samtools.util.RawComparableTupleBoundary.Part;
import htsjdk.samtools.util.RawComparableTupleBoundary.Trace;

public final class RawComparableTupleOracle {
    private static void row(String name, Trace trace, Object left, Object right) {
        String outcome;
        try {
            outcome = Integer.toString(RawComparableTupleBoundary.compare(trace, left, right));
        } catch (ClassCastException | NullPointerException ex) {
            outcome = ex.getClass().getName();
        }
        System.out.println(name + "=" + outcome + "|" + trace.events());
    }

    public static void main(String[] args) {
        Trace trace = new Trace();
        Part a = new Part(trace, 1, 0, Integer.MIN_VALUE);
        Part b = new Part(trace, 2, 0, -19);
        row("foreignArgument", trace, new ComparableTuple<>(a, b), new Object());

        trace = new Trace();
        a = new Part(trace, 1, 0, Integer.MIN_VALUE);
        b = new Part(trace, 2, 0, -19);
        row("baseTupleArgument", trace, new ComparableTuple<>(a, b), new Tuple<>(a, b));

        trace = new Trace();
        row("foreignReceiver", trace, new Object(), null);
        trace = new Trace();
        row("nullReceiver", trace, null, new Object());

        trace = new Trace();
        a = new Part(trace, 1, 0, Integer.MIN_VALUE);
        b = new Part(trace, 2, 0, -19);
        row("nullArgument", trace, new ComparableTuple<>(a, b), null);

        trace = new Trace();
        a = new Part(trace, 1, 0, Integer.MIN_VALUE);
        Part otherA = new Part(trace, 3, 1, 37);
        row("differentBindersSkip", trace, new ComparableTuple<>(a, "unreached"), new ComparableTuple<>(otherA, 4));

        trace = new Trace();
        a = new Part(trace, 1, 0, Integer.MIN_VALUE);
        otherA = new Part(trace, 3, 1, 37);
        row("differentBindersReverse", trace, new ComparableTuple<>(otherA, 4), new ComparableTuple<>(a, "unreached"));

        trace = new Trace();
        a = new Part(trace, 1, 0, Integer.MIN_VALUE);
        b = new Part(trace, 2, 0, -19);
        row("differentBindersReach", trace, new ComparableTuple<>(a, b), new ComparableTuple<>(a, "wrong second type"));

        trace = new Trace();
        a = new Part(trace, 1, 0, Integer.MIN_VALUE);
        b = new Part(trace, 2, 0, -19);
        row("equalFirstSignedSecond", trace, new ComparableTuple<>(a, b), new ComparableTuple<>(a, new Part(trace, 4, 1, 19)));

        trace = new Trace();
        a = new Part(trace, 1, 0, Integer.MIN_VALUE);
        b = new Part(trace, 2, 0, -19);
        row("differentFirstBinder", trace, new ComparableTuple<>(a, b), new ComparableTuple<>("wrong first type", b));

    }
}
