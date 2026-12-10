import java.io.IOException;
import java.io.OutputStream;

public final class ProgressStream extends OutputStream implements PositionView {
    private final OutputStream delegate;
    private int position;

    public ProgressStream(OutputStream delegate) { this.delegate = delegate; }
    @Override public int position() { return position; }
    @Override public void write(int value) throws IOException {
        position++;
        delegate.write(value);
    }
    @Override public void write(byte[] bytes) throws IOException {
        delegate.write(bytes);
        position += bytes.length;
    }
    @Override public void write(byte[] bytes, int offset, int length) throws IOException {
        position += length;
        delegate.write(bytes, offset, length);
    }
    @Override public void flush() throws IOException { delegate.flush(); }
    @Override public void close() throws IOException { super.close(); delegate.close(); }
}
