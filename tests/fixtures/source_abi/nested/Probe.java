package p;
class Thing {
    static class Meta {}
    int state;
    Thing(int initial) { state = initial; }
    Thing(Thing source) { state = source.state; }
    static Thing pass(Thing value) { return value; }
}
public class Probe {
    static int run() {
        Thing original = new Thing(7);
        Thing copy = new Thing(original);
        Thing alias = Thing.pass(original);
        copy.state = 5;
        alias.state = 9;
        return original.state * 10 + copy.state;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
