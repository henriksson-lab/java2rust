package p;
public class Thing {
    int state;
    Thing(int initial) { state = initial; }
    Thing(Thing source) { this(source, 0); }
    Thing(Thing source, int ignored) { state = source.state; }
    static Thing pass(Thing value) { return value; }
}
