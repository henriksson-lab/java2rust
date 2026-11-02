public class LowercaseParentProbe {
    public static class base {
        public static class parent {
            public static class Context { public int value() { return 17; } }
        }
    }
    public static class sub extends base.parent {}
    static sub.Context retained;
    static sub.Context make() { return new sub.Context(); }
    public static void main(String[] args) {
        retained = make();
        if (retained.value() != 17 || retained.getClass() != base.parent.Context.class) {
            throw new AssertionError();
        }
        System.out.println(0);
    }
}
