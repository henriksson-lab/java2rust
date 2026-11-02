public class InheritedParentQualifierProbe {
    static class Base {
        static class Parent {
            static class Context { int marker() { return 17; } }
        }
    }
    static class Mid extends Base {}
    static class Sub extends Mid.Parent {}
    Sub.Context field;
    Sub.Context make() { return new Sub.Context(); }
    public static void main(String[] args) {
        InheritedParentQualifierProbe probe = new InheritedParentQualifierProbe();
        probe.field = probe.make();
        if (probe.field.marker() != 17 || probe.field.getClass() != Base.Parent.Context.class) throw new AssertionError();
        System.out.println(0);
    }
}
