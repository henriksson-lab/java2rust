import htsjdk.samtools.util.LocationAware;
import htsjdk.samtools.util.PositionalOutputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.util.HexFormat;

public final class HtsjdkPositionalOutputOracle {
    private static final class Delegate extends OutputStream {
        private final ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        private final IOException failure = new IOException("delegated failure");
        private boolean fail;
        private int flushes;
        private int closes;

        @Override
        public void write(int value) throws IOException {
            if (fail) {
                throw failure;
            }
            bytes.write(value);
        }

        @Override
        public void write(byte[] values, int start, int count) throws IOException {
            if (fail) {
                throw failure;
            }
            bytes.write(values, start, count);
        }

        @Override
        public void flush() {
            flushes++;
        }

        @Override
        public void close() {
            closes++;
        }
    }

    public static void main(String[] args) throws IOException {
        Delegate delegate = new Delegate();
        PositionalOutputStream stream = new PositionalOutputStream(delegate);
        OutputStream output = stream;
        LocationAware location = stream;
        System.out.println("initial=" + location.getPosition());
        output.write(0x1ff);
        System.out.println("scalar=" + location.getPosition());
        output.write(new byte[] {1, 2, 3});
        System.out.println("array=" + location.getPosition());
        output.write(new byte[] {4, 5, 6}, 1, 2);
        System.out.println("slice=" + location.getPosition());
        output.write(new byte[0]);
        System.out.println("empty=" + location.getPosition());
        delegate.fail = true;
        try {
            output.write(new byte[] {7, 8});
            throw new AssertionError("delegate failure was swallowed");
        } catch (IOException ex) {
            System.out.println("failure=" + (ex == delegate.failure) + "|" + location.getPosition());
        }
        try {
            output.write((byte[]) null);
            throw new AssertionError("null array was accepted");
        } catch (NullPointerException ex) {
            System.out.println("nullArray=" + location.getPosition());
        }
        output.flush();
        output.close();
        System.out.println("delegate=" + HexFormat.of().formatHex(delegate.bytes.toByteArray())
                + "|" + delegate.flushes + "|" + delegate.closes);
    }
}
