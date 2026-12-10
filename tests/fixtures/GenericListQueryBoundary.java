import java.util.ArrayList;
import java.util.List;

public final class GenericListQueryBoundary {
    public static final class Bag<T> {
        private final List<T> values = new ArrayList<>();
        public void add(T value) { values.add(value); }
        public boolean has(T value) { return values.contains(value); }
        public int index(T value) { return values.indexOf(value); }
        public int forwarded(T value) { return index(value); }
        public void scan() { values.stream().forEach(value -> values.indexOf(value)); }
        public int size() { return values.size(); }
    }

    public static final class Key {
        private final Bag<Key> owner;
        private final int tag;
        private final RuntimeException failure;
        private boolean fail;

        public Key(Bag<Key> owner, int tag, RuntimeException failure) {
            this.owner = owner;
            this.tag = tag;
            this.failure = failure;
        }

        public void enableFailure() { fail = true; }

        @Override public boolean equals(Object other) {
            if (owner.size() != 2) throw new IllegalStateException("lost original bag");
            if (fail) throw failure;
            if (!(other instanceof Key)) return false;
            return tag == ((Key) other).tag;
        }

        @Override public int hashCode() { return tag; }
    }
}
