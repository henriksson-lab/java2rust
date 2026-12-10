import java.util.Arrays;
import java.util.concurrent.atomic.AtomicReference;
import picard.PicardException;
import picard.util.CircularByteBuffer;

public final class PicardCircularByteBufferOracle {
    private static void waitForBufferWait(Thread thread) {
        while (thread.isAlive() && thread.getState() != Thread.State.WAITING) {
            Thread.onSpinWait();
        }
        if (thread.getState() != Thread.State.WAITING) {
            throw new AssertionError("worker did not wait on the buffer");
        }
    }

    public static void main(String[] args) throws InterruptedException {
        CircularByteBuffer buffer = new CircularByteBuffer(5);
        byte[] destination = new byte[8];
        System.out.println("initial=" + buffer.getCapacity() + "|" + buffer.getBytesAvailableToRead()
                + "|" + buffer.isClosed());
        System.out.println("write=" + buffer.write(new byte[] {10, 11, 12, 13}, 0, 4));
        System.out.println("read=" + buffer.read(destination, 1, 3));
        byte[] input = {14, 15, 16};
        System.out.println("wrapWrite=" + buffer.write(input, 0, 3) + "|" + buffer.write(input, 1, 2));
        buffer.close();
        System.out.println("drain=" + buffer.isClosed() + "|" + buffer.getBytesAvailableToRead()
                + "|" + buffer.read(destination, 4, 4) + "|" + buffer.read(destination, 6, 2)
                + "|" + buffer.read(destination, 0, 1) + "|" + Arrays.toString(destination));
        try {
            buffer.write(input, 0, 1);
            throw new AssertionError("closed buffer accepted write");
        } catch (IllegalStateException ex) {
            System.out.println("closedWrite=" + ex.getMessage());
        }

        CircularByteBuffer exchange = new CircularByteBuffer(1);
        exchange.write(new byte[] {41}, 0, 1);
        AtomicReference<Throwable> failure = new AtomicReference<>();
        Thread writer = new Thread(() -> {
            try {
                if (exchange.write(new byte[] {42}, 0, 1) != 1) {
                    throw new AssertionError("waiting writer did not write");
                }
            } catch (Throwable ex) {
                failure.set(ex);
            }
        });
        writer.start();
        waitForBufferWait(writer);
        exchange.read(destination, 0, 1);
        writer.join();
        if (failure.get() != null) {
            throw new AssertionError("exchange failed", failure.get());
        }
        exchange.read(destination, 1, 1);
        System.out.println("exchange=" + destination[0] + "|" + destination[1]
                + "|" + exchange.getBytesAvailableToRead());

        Thread reader = new Thread(() -> {
            try {
                exchange.read(new byte[1], 0, 1);
                failure.set(new AssertionError("interrupted reader completed"));
            } catch (PicardException ex) {
                failure.set(ex);
            }
        });
        reader.start();
        waitForBufferWait(reader);
        reader.interrupt();
        reader.join();
        Throwable result = failure.get();
        if (!(result instanceof PicardException)) {
            throw new AssertionError("reader failed unexpectedly", result);
        }
        System.out.println("interruption=" + result.getMessage() + "|" + result.getCause().getClass().getName());
    }
}
