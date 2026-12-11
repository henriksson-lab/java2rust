import java.util.NavigableMap;
import java.util.TreeMap;

public final class GenericCheckedFieldProbe<K extends Comparable> {
    private final NavigableMap<K, Bin<K>> entries;
    private int receiverEvaluations;
    private int rhsEvaluations;

    public static class Bin<K extends Comparable> {
        private double value;

        public double value() {
            return value;
        }
    }

    GenericCheckedFieldProbe() {
        this.entries = new TreeMap<>();
    }

    Bin<K> insert(K key) {
        Bin<K> bin = new Bin<>();
        entries.put(key, bin);
        return bin;
    }

    Bin<K> find(K key) {
        receiverEvaluations++;
        return entries.get(key);
    }

    Bin<K> peek(K key) {
        return entries.get(key);
    }

    double rhs(K key, boolean fail) {
        rhsEvaluations++;
        entries.get(key).value = 40;
        if (fail) {
            throw new IllegalStateException("rhs");
        }
        return 2;
    }

    void incrementFromCall(K key, boolean fail) {
        find(key).value += rhs(key, fail);
    }

    void incrementLocal(K key, double amount) {
        Bin<K> bin = entries.get(key);
        bin.value += amount;
    }

    public static void main(String[] args) {
        GenericCheckedFieldProbe<String> probe = new GenericCheckedFieldProbe<>();
        Bin<String> alias = probe.insert("live");
        probe.incrementLocal("live", 3);
        probe.incrementFromCall("live", false);
        System.out.println("shared:" + (alias == probe.peek("live")) + ":" + alias.value()
                + ":" + probe.receiverEvaluations + ":" + probe.rhsEvaluations);
        try {
            probe.incrementFromCall("live", true);
        } catch (IllegalStateException expected) {
            System.out.println("rhs failure:" + alias.value() + ":" + probe.receiverEvaluations
                    + ":" + probe.rhsEvaluations);
        }
        try {
            probe.incrementFromCall("absent", false);
        } catch (NullPointerException expected) {
            System.out.println("null:" + alias.value() + ":" + probe.receiverEvaluations
                    + ":" + probe.rhsEvaluations);
        }
    }
}
