public class HeaderOwnMemberProbe {
    static class Parent {
        static class Context { int marker() { return 17; } }
    }
    static class Child extends Parent {
        static class Parent {
            static class Context { int marker() { return 29; } }
        }
    }
    Child.Context field;
    Child.Context make() { return new Child.Context(); }
    public static void main(String[] args) {
        HeaderOwnMemberProbe probe = new HeaderOwnMemberProbe();
        probe.field = probe.make();
        if (probe.field.marker() != 17 || probe.field.getClass() != Parent.Context.class) throw new AssertionError();
        System.out.println(0);
    }
}
