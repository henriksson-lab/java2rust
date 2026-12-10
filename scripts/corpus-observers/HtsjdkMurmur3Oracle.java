import htsjdk.samtools.util.Murmur3;
import java.lang.reflect.Method;

public final class HtsjdkMurmur3Oracle {
    private static final class TracedSequence implements CharSequence {
        private final String value;
        private final StringBuilder trace;
        private final RuntimeException failure;

        private TracedSequence(String value, StringBuilder trace) {
            this(value, trace, null);
        }

        private TracedSequence(String value, StringBuilder trace, RuntimeException failure) {
            this.value = value;
            this.trace = trace;
            this.failure = failure;
        }

        public int length() {
            trace.append("length;");
            return value.length();
        }

        public char charAt(int index) {
            trace.append(index).append(';');
            if (index == 1 && failure != null) {
                throw failure;
            }
            return value.charAt(index);
        }

        public CharSequence subSequence(int start, int end) {
            throw new AssertionError("hash must read code units directly");
        }

        public String toString() {
            throw new AssertionError("hash must use CharSequence dispatch");
        }
    }

    public static void main(String[] args) throws Exception {
        Method hashInt = Murmur3.class.getDeclaredMethod("hashInt", int.class);
        Method hashLong = Murmur3.class.getDeclaredMethod("hashLong", long.class);
        hashInt.setAccessible(true);
        hashLong.setAccessible(true);
        String[] cases = {"", "a", "ab", "abc", "abcdef", "a\u0000\u0080", "\uD83D\uDE00",
                "\uD800a\uDC00", "\uFFFF\u8000\u0001"};
        for (int seed : new int[] {0, 1, -1, Integer.MIN_VALUE, Integer.MAX_VALUE}) {
            Murmur3 hash = new Murmur3(seed);
            for (int index = 0; index < cases.length; index++) {
                System.out.printf("text=%d,%d,%d%n", seed, index, hash.hashUnencodedChars(cases[index]));
            }
            StringBuilder trace = new StringBuilder();
            int traced = hash.hashUnencodedChars(new TracedSequence("a\uD83D\uDE00", trace));
            System.out.printf("sequence=%d,%d,%s%n", seed, traced, trace);
            for (int value : new int[] {0, -1, Integer.MIN_VALUE, 0x10203040}) {
                System.out.printf("int=%d,%d,%d%n", seed, value, hashInt.invoke(hash, value));
            }
            for (long value : new long[] {0, -1, Long.MIN_VALUE, 0xFEDCBA9876543210L}) {
                System.out.printf("long=%d,%d,%d%n", seed, value, hashLong.invoke(hash, value));
            }
        }
        Murmur3 hash = new Murmur3(0);
        StringBuilder trace = new StringBuilder();
        RuntimeException failure = new IllegalStateException("stop at charAt(1)");
        try {
            hash.hashUnencodedChars(new TracedSequence("abc", trace, failure));
            throw new AssertionError("CharSequence exception was swallowed");
        } catch (IllegalStateException ex) {
            System.out.printf("failure=%b,%s%n", ex == failure, trace);
        }
        try {
            hash.hashUnencodedChars(null);
            throw new AssertionError("null input reached the hash");
        } catch (NullPointerException ex) {
            System.out.println("null=" + ex.getClass().getName());
        }
    }
}
