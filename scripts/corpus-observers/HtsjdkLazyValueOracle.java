import htsjdk.samtools.util.Lazy;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;

public final class HtsjdkLazyValueOracle {
    public static void main(String[] args) throws InterruptedException {
        Object result = new Object();
        int[] calls = {0};
        Lazy<Object> value = new Lazy<>(() -> {
            calls[0]++;
            return result;
        });
        System.out.println("before=" + value.isInitialized() + "|" + calls[0]);
        System.out.println("first=" + (value.get() == result) + "|" + value.isInitialized() + "|" + calls[0]);
        System.out.println("second=" + (value.get() == result) + "|" + calls[0]);

        calls[0] = 0;
        Lazy<Object> empty = new Lazy<>(() -> {
            calls[0]++;
            return null;
        });
        System.out.println("null=" + (empty.get() == null && empty.get() == null)
                + "|" + empty.isInitialized() + "|" + calls[0]);

        calls[0] = 0;
        IllegalStateException failure = new IllegalStateException("retry me");
        Lazy<Object> retry = new Lazy<>(() -> {
            if (calls[0]++ == 0) {
                throw failure;
            }
            return result;
        });
        try {
            retry.get();
            throw new AssertionError("supplier failure was swallowed");
        } catch (IllegalStateException ex) {
            System.out.println("failure=" + (ex == failure) + "|" + retry.isInitialized() + "|" + calls[0]);
        }
        System.out.println("retry=" + (retry.get() == result) + "|" + retry.isInitialized() + "|" + calls[0]);
        System.out.println("retried=" + (retry.get() == result) + "|" + calls[0]);

        Lazy.LazyInitializer<Object> legacy = () -> result;
        System.out.println("defaultBridge=" + (new Lazy<>(legacy).get() == result));
        Lazy<Object> missing = new Lazy<>(null);
        try {
            missing.get();
            throw new AssertionError("null supplier was accepted");
        } catch (NullPointerException ex) {
            System.out.println("missingSupplier=" + missing.isInitialized());
        }

        AtomicReference<Lazy<Object>> outer = new AtomicReference<>();
        calls[0] = 0;
        outer.set(new Lazy<>(() -> {
            if (calls[0]++ == 0) {
                if (outer.get().get() != result) {
                    throw new AssertionError("nested get lost supplier result");
                }
                throw failure;
            }
            return result;
        }));
        try {
            outer.get().get();
            throw new AssertionError("outer failure was swallowed");
        } catch (IllegalStateException ex) {
            System.out.println("reentrantFailure=" + (ex == failure)
                    + "|" + outer.get().isInitialized() + "|" + (outer.get().get() == result)
                    + "|" + calls[0]);
        }

        calls[0] = 0;
        Object replacement = new Object();
        outer.set(new Lazy<>(() -> {
            if (calls[0]++ == 0) {
                if (outer.get().get() != result) {
                    throw new AssertionError("nested get lost supplier result");
                }
                return replacement;
            }
            return result;
        }));
        System.out.println("reentrantSuccess=" + (outer.get().get() == replacement
                && outer.get().get() == replacement) + "|" + calls[0]);

        AtomicInteger concurrentCalls = new AtomicInteger();
        Lazy<Object> concurrent = new Lazy<>(() -> {
            concurrentCalls.incrementAndGet();
            return result;
        });
        CountDownLatch start = new CountDownLatch(1);
        Object[] observations = new Object[2];
        Thread first = new Thread(() -> read(concurrent, start, observations, 0));
        Thread second = new Thread(() -> read(concurrent, start, observations, 1));
        first.start();
        second.start();
        start.countDown();
        first.join();
        second.join();
        System.out.println("concurrent=" + (observations[0] == result && observations[1] == result)
                + "|" + concurrent.isInitialized() + "|" + concurrentCalls.get());
    }

    private static void read(Lazy<Object> value, CountDownLatch start, Object[] out, int index) {
        try {
            start.await();
        } catch (InterruptedException ex) {
            throw new AssertionError(ex);
        }
        out[index] = value.get();
    }
}
