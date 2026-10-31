package producer;
public final class Peer {
    public static final Peer ZERO = new Peer();
    public static final Peer ONE = new Peer();
    public Atom one() { return Atom.ONE; }
    public Atom zero() { return Atom.ZERO; }
}
