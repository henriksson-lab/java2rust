import java.io.*;
public class SequenceAppendOracle {
    static class Sequence implements CharSequence {
        final String value = "abc";
        final StringBuilder trace = new StringBuilder();
        int mode;
        Appendable sink;
        public int length() { trace.append('L'); return value.length(); }
        public char charAt(int index) {
            trace.append('C').append(index);
            if (mode == 1 && index == 1) throw new IllegalStateException("read");
            if (mode == 5 && index == 0) {
                try { sink.append('!'); } catch (IOException ex) { throw new RuntimeException(ex); }
            }
            return value.charAt(index);
        }
        public CharSequence subSequence(int start, int end) {
            trace.append('S').append(start).append(end);
            if (mode == 4) return null;
            return value.subSequence(start, end);
        }
        public String toString() {
            trace.append('T');
            if (mode == 2) return null;
            if (mode == 3) throw new IllegalArgumentException("text");
            return value;
        }
    }
    static void run(String kind, int mode, boolean range) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        Appendable sink = kind.equals("builder") ? new StringBuilder("p")
            : kind.equals("buffer") ? new StringBuffer("p")
            : kind.equals("writer") ? new StringWriter()
            : new PrintStream(bytes);
        if (kind.equals("writer") || kind.equals("print")) sink.append('p');
        Sequence value = new Sequence(); value.mode = mode; value.sink = sink;
        String status = "ok";
        try { if (range) sink.append(value, 1, 3); else sink.append(value); }
        catch (Exception ex) { status = ex.getClass().getSimpleName(); }
        String text = kind.equals("print") ? bytes.toString("UTF-8") : sink.toString();
        System.out.println(kind + ":" + mode + ":" + range + ":" + status + ":" + text + ":" + value.trace);
    }
    public static void main(String[] args) throws Exception {
        for (String kind : new String[] {"builder", "buffer", "writer", "print"}) {
            for (int mode = 0; mode <= 5; mode++) {
                run(kind, mode, false);
                run(kind, mode, true);
            }
        }
    }
}
