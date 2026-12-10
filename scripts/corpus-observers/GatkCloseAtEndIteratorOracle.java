import java.io.IOException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Iterator;
import java.util.NoSuchElementException;
import java.util.function.Consumer;
import org.broadinstitute.hellbender.utils.iterators.CloseAtEndIterator;

public final class GatkCloseAtEndIteratorOracle {
    public static void main(String[] args) {
        ArrayList<Integer> values = new ArrayList<>(Arrays.asList(1, null, 3));
        int[] closes = {0};
        Iterator<Integer> cursor = new CloseAtEndIterator<>(values.iterator(), () -> closes[0]++);
        System.out.println("start=" + cursor.hasNext() + "|" + closes[0]);
        System.out.println("first=" + cursor.next());
        cursor.remove();
        System.out.println("remove=" + values);
        ArrayList<Integer> remaining = new ArrayList<>();
        cursor.forEachRemaining(remaining::add);
        System.out.println("remaining=" + remaining + "|" + closes[0]);
        try {
            cursor.next();
            throw new AssertionError("exhausted iterator returned a value");
        } catch (NoSuchElementException ex) {
            System.out.println("exhausted=" + closes[0]);
        }
        System.out.println("close=" + cursor.hasNext() + "|" + closes[0]);
        System.out.println("closeAgain=" + cursor.hasNext() + "|" + closes[0]);

        IOException closeFailure = new IOException("close failed");
        Iterator<Integer> failingClose = new CloseAtEndIterator<>(
                remaining.subList(0, 0).iterator(), () -> { throw closeFailure; });
        try {
            failingClose.hasNext();
            throw new AssertionError("close exception did not propagate");
        } catch (RuntimeException ex) {
            System.out.println("closeFailure=" + (ex.getCause() == closeFailure));
        }
        IllegalStateException failure = new IllegalStateException("iterator failed");
        Iterator<Integer> delegate = new Iterator<>() {
            public boolean hasNext() { throw failure; }
            public Integer next() { throw failure; }
            public void forEachRemaining(Consumer<? super Integer> action) {
                action.accept(7);
                throw failure;
            }
        };
        Iterator<Integer> failingDelegate = new CloseAtEndIterator<>(delegate, () -> closes[0]++);
        try {
            failingDelegate.hasNext();
            throw new AssertionError("delegate exception did not propagate");
        } catch (IllegalStateException ex) {
            System.out.println("hasNextFailure=" + (ex == failure) + "|" + closes[0]);
        }
        try {
            failingDelegate.forEachRemaining(value -> System.out.println("callback=" + value));
            throw new AssertionError("delegate forEachRemaining did not propagate");
        } catch (IllegalStateException ex) {
            System.out.println("remainingFailure=" + (ex == failure) + "|" + closes[0]);
        }
    }
}
