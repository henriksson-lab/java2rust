package p;
public class Probe {
    static int run() {
        Thing original = new Thing(7);
        Thing copy = new Thing(original);
        Thing alias = Peer.pass(original);
        copy.state = 5;
        alias.state = 9;
        return original.state * 10 + copy.state;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
