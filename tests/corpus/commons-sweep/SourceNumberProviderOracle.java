public class SourceNumberProviderOracle {
    public static void main(String[] args) {
        SourceNumberProviderProbe.Mutable owner = SourceNumberProviderProbe.make(7);
        Number view = owner;
        SourceNumberProviderProbe.assign(owner, 11);
        System.out.println(view == owner && view.getClass() == SourceNumberProviderProbe.Mutable.class);
        System.out.println(view.intValue());
        System.out.println(view.longValue());
        System.out.println(view.floatValue());
        System.out.println(view.doubleValue());
        System.out.println(view.byteValue());
        System.out.println(view.shortValue());
        System.out.println(SourceNumberProviderProbe.reads(owner));
        java.util.function.Supplier<Number> escape = () -> view;
        Number later = escape.get();
        SourceNumberProviderProbe.assign(owner, 13);
        System.out.println(later == view && later.longValue() == 13);
        SourceNumberProviderProbe.reenter(owner);
        System.out.println(later.byteValue());
        System.out.println(SourceNumberProviderProbe.reads(owner));
        SourceNumberProviderProbe.fail(owner);
        boolean caught = false;
        try { later.shortValue(); } catch (IllegalStateException expected) { caught = true; }
        System.out.println(caught && SourceNumberProviderProbe.reads(owner) == 10);
    }
}
