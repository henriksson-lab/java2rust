public class InheritedNumberProviderOracle {
    public static void main(String[] args) {
        InheritedNumberProviderProbe.Generic<Object> generic = InheritedNumberProviderProbe.generic(new Object());
        Number g = generic;
        System.out.println(g == generic && g.getClass() == InheritedNumberProviderProbe.Generic.class
            && g.intValue() == 19 && g.longValue() == 19);
        System.out.println(g.floatValue() == 19 && g.doubleValue() == 19);
        System.out.println(g.byteValue() == 19 && g.shortValue() == 19 && InheritedNumberProviderProbe.genericReads(generic) == 6);
        InheritedNumberProviderProbe.Leaf leaf = InheritedNumberProviderProbe.leaf();
        Number l = leaf;
        System.out.println(l == leaf && l.getClass() == InheritedNumberProviderProbe.Leaf.class);
        System.out.println(l.intValue() == 10 && l.longValue() == 10);
        System.out.println(l.floatValue() == 7 && l.doubleValue() == 7);
        System.out.println(l.byteValue() == 10 && l.shortValue() == 10);
        System.out.println(InheritedNumberProviderProbe.leafReads(leaf) == 6);
    }
}
