// Source producer gate: real Java declarations, translated without generated-body edits.
// Pattern's source-call argument adaptation is tested separately.
public class SourceSequenceProducerProbe {
    public static java.util.regex.Pattern pattern() { return java.util.regex.Pattern.compile("(.)"); }
    static final class Local implements CharSequence {
        final StringBuilder value;
        final StringBuilder trace = new StringBuilder();
        int reads;
        boolean nullText, nullSlice, failLength;
        int failRead = -1;
        Local(String text) { value = new StringBuilder(text); }
        public int length() {
            trace.append('L');
            if (failLength) throw new IllegalStateException("length failed");
            return value.length();
        }
        public char charAt(int index) {
            trace.append('C').append(index);
            if (failRead == index) throw new IllegalStateException("read failed");
            reads++;
            return value.charAt(index);
        }
        public CharSequence subSequence(int start, int end) {
            trace.append('S').append(start).append(':').append(end);
            if (nullSlice) return null;
            return value.subSequence(start, end);
        }
        public String toString() {
            trace.append('T');
            if (nullText) return null;
            return value.toString();
        }
    }
    static final class Sync implements CharSequence {
        final StringBuilder value;
        final StringBuilder trace = new StringBuilder();
        int reads;
        boolean nullText, nullSlice, failLength;
        int failRead = -1;
        Sync(String text) { value = new StringBuilder(text); }
        public int length() {
            trace.append('L');
            if (failLength) throw new IllegalStateException("length failed");
            return value.length();
        }
        public char charAt(int index) {
            trace.append('C').append(index);
            if (failRead == index) throw new IllegalStateException("read failed");
            reads++;
            return value.charAt(index);
        }
        public CharSequence subSequence(int start, int end) {
            trace.append('S').append(start).append(':').append(end);
            if (nullSlice) return null;
            return value.subSequence(start, end);
        }
        public String toString() {
            trace.append('T');
            if (nullText) return null;
            return value.toString();
        }
    }
    static final Sync SHARED = new Sync("a");
    public static Local local() {
        Local source = new Local("a");
        Local alias = source;
        alias.reads = 1;
        if (source.reads != 1) throw new IllegalStateException("lost source alias");
        source.reads = 0;
        return source;
    }
    public static Sync shared() { return SHARED; }
    public static void changeLocal(Local source) { source.value.setCharAt(0, 'b'); }
    public static String traceLocal(Local source) { return source.trace.toString(); }
    public static int readsLocal(Local source) { return source.reads; }
    public static void flagsLocal(Local source, int flags) {
        source.nullText = (flags & 1) != 0;
        source.nullSlice = (flags & 2) != 0;
        source.failLength = (flags & 4) != 0;
        source.failRead = (flags & 8) != 0 ? 0 : -1;
    }
    public static void changeSync(Sync source) { source.value.setCharAt(0, 'b'); }
    public static String traceSync(Sync source) { return source.trace.toString(); }
    public static int readsSync(Sync source) { return source.reads; }
    public static void flagsSync(Sync source, int flags) {
        source.nullText = (flags & 1) != 0;
        source.nullSlice = (flags & 2) != 0;
        source.failLength = (flags & 4) != 0;
        source.failRead = (flags & 8) != 0 ? 0 : -1;
    }
}
