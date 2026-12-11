public final class RawComparableCallerOracle {
    private static void row(String name, RawComparableCaller.Trace trace, Object left, Object right) {
        try {
            int result = RawComparableCaller.compare(trace, left, right);
            System.out.println(name + "=" + result + "|" + trace.events());
        } catch (ClassCastException | NullPointerException ex) {
            System.out.println(name + "=" + ex.getClass().getName() + "|" + trace.events());
        }
    }

    public static void main(String[] args) {
        RawComparableCaller.Trace trace = new RawComparableCaller.Trace();
        row("foreignReceiver", trace, new Object(), null);
        trace = new RawComparableCaller.Trace();
        row("nullReceiver", trace, null, new Object());
        trace = new RawComparableCaller.Trace();
        row("foreignArgument", trace, RawComparableCaller.makePart(trace, -713), new Object());
        trace = new RawComparableCaller.Trace();
        row("nullArgument", trace, RawComparableCaller.makePart(trace, -713), null);
        trace = new RawComparableCaller.Trace();
        row("signed", trace, RawComparableCaller.makePart(trace, Integer.MIN_VALUE),
                RawComparableCaller.makePart(trace, 903));
    }
}
