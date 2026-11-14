public class InstanceEscapeProbe {
    static Constructed saved;
    static int defaultSeen;
    static class Constructed {
        int first;
        { saved = this; defaultSeen = read(); }
        int later = 7;
        { first = 9; }
        int read() { return later; }
        Constructed() { first += 1; }
    }
    static Parent parentSaved;
    static int virtualDefault;
    static class Parent {
        Parent() { parentSaved = this; virtualDefault = read(); }
        int read() { return -1; }
    }
    static class Child extends Parent {
        int value = 7;
        { value = 9; }
        Child() { super(); }
        int read() { return value; }
    }
    public static int run() {
        Constructed value = new Constructed();
        if (value != saved || defaultSeen != 0 || saved.first != 10 || saved.later != 7) return 1;
        saved.first = 12;
        if (value.first != 12) return 2;
        Child child = new Child();
        if (virtualDefault != 0 || parentSaved.read() != 9 || child.read() != 9) return 3;
        child.value = 11;
        if (parentSaved.read() != 11) return 4;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
