import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStream;

public final class PositionalOutputDelegate extends OutputStream {
    private final ByteArrayOutputStream bytes = new ByteArrayOutputStream();
    private final IOException failure = new IOException("delegated failure");
    private boolean fail;
    private int flushes;
    private int closes;

    @Override public void write(int value) throws IOException {
        if (fail) throw failure;
        bytes.write(value);
    }

    @Override public void write(byte[] values, int start, int count) throws IOException {
        if (fail) throw failure;
        bytes.write(values, start, count);
    }

    @Override public void flush() { flushes++; }
    @Override public void close() { closes++; }

    public void failWrites() { fail = true; }
    public IOException failure() { return failure; }
    public int flushes() { return flushes; }
    public int closes() { return closes; }
    public byte[] snapshot() { return bytes.toByteArray(); }
}
