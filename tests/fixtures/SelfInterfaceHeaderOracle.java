
public class SelfInterfaceHeaderOracle {
    public static void main(String[] args) {
        SelfInterfaceHeaderDerived value = new SelfInterfaceHeaderDerived(1);
        SelfInterfaceHeaderView direct = value.view();
        if (direct != value) throw new AssertionError("return identity");
        direct.set(7);
        if (value.get() != 7) throw new AssertionError("return alias");
        SelfInterfaceHeaderView passed = value.passed();
        if (passed != value || value.remembered() != value) throw new AssertionError("retained argument identity");
        value.remembered().set(11);
        if (passed.get() != 11 || value.get() != 11) throw new AssertionError("retained argument alias");
        if (direct.touch() != 2 || passed.touch() != 3) throw new AssertionError("retained payload identity");
        if (value.probe() != 23 || direct.get() != 23) throw new AssertionError("reentrant argument order");
        SelfInterfaceHeaderBase base = value.same(); base.setBase(31);
        if (base != value || direct.get() != 31) throw new AssertionError("hierarchy alias");
        System.out.println(0);
    }
}
