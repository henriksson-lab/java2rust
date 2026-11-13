
interface Product<T> {
    Product<T> copy();
}

class TextProduct implements Product<String> {
    public TextProduct copy() {
        throw new RuntimeException("copy failed");
    }
}

class SuccessfulTextProduct implements Product<String> {
    final int marker;
    SuccessfulTextProduct(int marker) { this.marker = marker; }
    public SuccessfulTextProduct copy() {
        if (marker < 0) throw new RuntimeException("negative marker");
        return new SuccessfulTextProduct(marker);
    }
}

public class FallibleCovariantCopyProbe {
    static int run() {
        Product<String> failing = new TextProduct();
        try {
            failing.copy();
            return 1;
        } catch (RuntimeException failure) {
            if (!"copy failed".equals(failure.getMessage())) return 2;
        }
        Product<String> original = new SuccessfulTextProduct(7);
        Product<String> first = original.copy();
        if (first == null || first == original) return 3;
        Product<String> second = first.copy();
        if (second == null || second == first || second == original) return 4;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
