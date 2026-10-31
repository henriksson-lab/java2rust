package consumer;
import producer.Atom;
import producer.Peer;
public class StaticOwnerProbe {
    static Atom one() { return Atom.ONE; }
    static Atom zero() { return Atom.ZERO; }
    public static int run() {
        Peer peer = Peer.ONE;
        if (one() != Atom.ONE || zero() != Atom.ZERO) return 1;
        if (peer.one() != Atom.ONE || peer.zero() != Atom.ZERO) return 2;
        if (one().read() != 1 || zero().read() != 0) return 3;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
