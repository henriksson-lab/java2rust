public class ConstructionIdentityProbe {
    static Parent saved;
    static int calls;
    static class Parent {
        Parent() { saved = this; calls++; }
        int read() { return -1; }
    }
    static class Child extends Parent {
        int value = 7;
        Child() { super(); }
        int read() { return value; }
    }
    public static int run() {
        Child value = new Child();
        Parent parent = saved;
        if (calls != 1 || parent != value) return 1;
        if (System.identityHashCode(parent) != System.identityHashCode(value)) return 2;
        Child recovered = (Child) parent;
        if (recovered != value) return 3;
        recovered.value = 13;
        if (value.value != 13 || parent.read() != 13) return 4;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
