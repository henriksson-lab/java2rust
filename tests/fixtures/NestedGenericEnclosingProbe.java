public class NestedGenericEnclosingProbe {
    static class Base<T> {
        class Middle { class Leaf { T value; } }
    }
    static class Sub extends Base<String> {}
    static class MiddleSub extends Sub.Middle {
        MiddleSub(Sub outer) { outer.super(); }
    }
    MiddleSub.Leaf field;
    public static void main(String[] args) {
        NestedGenericEnclosingProbe probe = new NestedGenericEnclosingProbe();
        Sub outer = new Sub();
        MiddleSub middle = new MiddleSub(outer);
        probe.field = middle.new Leaf();
        probe.field.value = "bound";
        if (!probe.field.value.equals("bound") || probe.field.getClass() != Base.Middle.Leaf.class) throw new AssertionError();
        System.out.println(0);
    }
}
