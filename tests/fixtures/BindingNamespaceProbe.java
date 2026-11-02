public class BindingNamespaceProbe {
    int Integer = 3;
    BindingNamespaceProbe() {}
    BindingNamespaceProbe(int Integer) { this.Integer = Integer; }
    int shadow() { int Integer = 4; return this.Integer * 10 + Integer; }
    static int names() {
        int Some = 1, None = 2, Ok = 3, Err = 4;
        int Foo = 5, foo = 6, __java_value_Foo = 7;
        return Some + None + Ok + Err + Foo + foo + __java_value_Foo;
    }
    static int parameter(int Foo, int foo, int __java_value_Foo) {
        return Foo * 100 + foo * 10 + __java_value_Foo;
    }
    static int nested(int __java_value_Foo) {
        { int Foo = 5; return Foo + __java_value_Foo; }
    }
    static int callback(int __java_value_Some) {
        java.util.function.IntUnaryOperator op = Some -> Some + __java_value_Some;
        return op.applyAsInt(5);
    }
    static int pattern(Object value) {
        if (value instanceof java.lang.String Some) return Some.length();
        return 0;
    }
    static int qualified() { int Math = 17; return Math + java.lang.Math.abs(-2); }
    public static void main(String[] args) {
        if (names() != 28 || new BindingNamespaceProbe().shadow() != 34 || qualified() != 19
                || parameter(1, 2, 3) != 123 || nested(7) != 12 || callback(7) != 12
                || new BindingNamespaceProbe(8).Integer != 8 || pattern("abc") != 3 || pattern(null) != 0)
            throw new AssertionError();
        System.out.println(0);
    }
}
