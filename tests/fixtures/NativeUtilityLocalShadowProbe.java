import java.util.Objects;
import java.util.Spliterator;
import java.util.function.Consumer;

public class NativeUtilityLocalShadowProbe {
    interface Item {}
    static final class Fake {
        Consumer<? super Item> saved;
        Consumer<? super Item> requireNonNull(Consumer<? super Item> action, String message) {
            saved = action;
            return action;
        }
    }
    static final class Cursor implements Spliterator<Item> {
        final Fake fake;
        Cursor(Fake fake) { this.fake = fake; }
        public boolean tryAdvance(Consumer<? super Item> action) {
            Fake Objects = this.fake;
            Objects.requireNonNull(action, "x");
            action.accept(null);
            return true;
        }
        public void forEachRemaining(Consumer<? super Item> action) {}
        public Spliterator<Item> trySplit() { return null; }
        public long estimateSize() { return 0; }
        public int characteristics() { return 0; }
    }
    public static void main(String[] args) {
        Fake fake = new Fake();
        Cursor source = new Cursor(fake);
        int[] calls = {0};
        Consumer<Item> action = value -> { if (value != null) throw new AssertionError(); calls[0]++; };
        source.tryAdvance(action);
        if (fake.saved != action || calls[0] != 1) throw new AssertionError();
        System.out.println("retained=true:calls=1");
    }
}
