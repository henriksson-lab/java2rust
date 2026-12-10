import java.io.IOException;
import java.io.OutputStream;

public final class StreamReferenceCaller extends OutputStream {
    private final IOException failure = new IOException("delegate");
    private PositionView position;
    private byte[] original;
    private int observed;
    private int scalar;
    private int whole;
    private int range;
    private int flushes;
    private int closes;

    @Override public void write(int value) throws IOException {
        observed = position.position();
        scalar = value;
        if (value == 257) throw failure;
    }
    @Override public void write(byte[] bytes) {
        if (bytes == original) ++whole;
        bytes[0] = 9;
    }
    @Override public void write(byte[] bytes, int offset, int length) {
        if (bytes == null && offset == -4 && length == 7) ++range;
    }
    @Override public void flush() { ++flushes; }
    @Override public void close() { ++closes; }

    public static String probe() throws IOException {
        StreamReferenceCaller delegate = new StreamReferenceCaller();
        ProgressStream stream = new ProgressStream(delegate);
        OutputStream output = stream;
        PositionView location = stream;
        delegate.position = location;
        delegate.original = new byte[] {1, 2};
        boolean exact = false;
        try { output.write(257); } catch (IOException thrown) { exact = thrown == delegate.failure; }
        output.write(delegate.original);
        output.write(null, -4, 7);
        output.flush();
        output.close();
        output.close();
        ProgressStream nil = new ProgressStream(null);
        boolean nilDelegate = false;
        try { nil.write(0); } catch (NullPointerException thrown) { nilDelegate = true; }
        return exact + "|" + delegate.observed + "|" + delegate.scalar + "|" + delegate.whole
                + "|" + delegate.original[0] + "|" + delegate.range + "|" + location.position()
                + "|" + delegate.flushes + "|" + delegate.closes + "|" + nilDelegate + "|" + nil.position();
    }
}
