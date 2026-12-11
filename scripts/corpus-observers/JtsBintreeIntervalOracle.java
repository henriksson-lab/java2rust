import org.locationtech.jts.index.bintree.Interval;

public final class JtsBintreeIntervalOracle {
    public static void main(String[] args) {
        Interval empty = new Interval();
        System.out.println("empty=" + empty + "|" + empty.getWidth() + "|" + empty.contains(0));
        Interval normalized = new Interval(5.5, -2.0);
        System.out.println("normalized=" + normalized + "|" + normalized.getMin() + "|" + normalized.getMax());
        Interval snapshot = new Interval(normalized);
        normalized.expandToInclude(new Interval(14.0, 7.0));
        System.out.println("expanded=" + normalized + "|" + normalized.getWidth() + "|" + snapshot);
        System.out.println("object-overlap=" + normalized.overlaps(snapshot) + "|" + normalized.overlaps(new Interval(15, 16)));
        System.out.println("touch=" + normalized.overlaps(14, 14) + "|" + normalized.overlaps(14.25, 16));
        System.out.println("contains=" + normalized.contains(snapshot) + "|" + snapshot.contains(normalized)
                + "|" + normalized.contains(-2, 14) + "|" + normalized.contains(15));
        normalized.init(3, -9);
        System.out.println("reinit=" + normalized + "|" + normalized.overlaps(-11, -9));
        normalized.expandToInclude(normalized);
        System.out.println("self=" + normalized + "|" + normalized.overlaps(normalized)
                + "|" + normalized.contains(normalized));
        Interval signed = new Interval(-0.0, 0.0);
        System.out.println("signed-zero=" + signed + "|" + signed.getWidth());
    }
}
