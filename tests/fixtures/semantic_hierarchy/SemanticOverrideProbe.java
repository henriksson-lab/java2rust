package signatures;

interface Addition<T> {
    T add(T other);
}
interface Operators<T> extends Addition<T> {}
final class Scalar implements Operators<Scalar> {
    private final int state;
    Scalar(int state) { this.state = state; }
    public Scalar add(Scalar other) { return new Scalar(state + other.state); }
    public Scalar add(double other) { return new Scalar(state + (int) other); }
    public int value() { return state; }
}
public class SemanticOverrideProbe {
    public static int run() {
        Scalar left = new Scalar(4);
        Scalar right = new Scalar(5);
        Scalar result = left.add(right).add(2.0);
        if (result.value() != 11) return 1;
        if (left.value() != 4) return 2;
        if (right.value() != 5) return 3;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
