public class InstanceOrderProbe {
    static int log;
    static int mark(int value) { log = log * 10 + value; return value; }
    static class Ordered {
        int a = mark(1);
        { int a = 10; this.a += a; mark(2); }
        int b = mark(3);
        { int a = 20; b += a; mark(4); }
        int result;
        Ordered() { this(7); }
        Ordered(int a) { result = this.a + b + a; mark(5); }
    }
    static class Parent {
        int parent = mark(1);
        { parent += mark(2); }
        Parent() { mark(3); }
    }
    static class Child extends Parent {
        int child = mark(4);
        { child += mark(5); }
        Child() { super(); mark(6); }
    }
    static class Implicit { int value; { value = 15; } }
    public static int run() {
        log = 0;
        Ordered first = new Ordered();
        if (log != 12345 || first.a != 11 || first.b != 23 || first.result != 41) return 1;
        log = 0;
        Ordered second = new Ordered(2);
        if (log != 12345 || second.result != 36 || first.result != 41) return 2;
        log = 0;
        Child child = new Child();
        if (log != 123456 || child.parent != 3 || child.child != 9) return 3;
        if (new Implicit().value != 15) return 4;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
