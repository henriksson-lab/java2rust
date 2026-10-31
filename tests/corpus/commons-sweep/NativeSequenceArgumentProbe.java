public class NativeSequenceArgumentProbe {
    static class Sequence implements CharSequence {
        final StringBuilder value = new StringBuilder("abc");
        int reads, lengths;
        boolean fail;
        public int length() { lengths++; return value.length(); }
        public char charAt(int index) {
            reads++;
            if (fail && index == 1) throw new IllegalStateException("read");
            return value.charAt(index);
        }
        public CharSequence subSequence(int start, int end) { return value.subSequence(start, end); }
        public String toString() { throw new IllegalStateException("unexpected text conversion"); }
    }
    public static int run() {
        Sequence sequence = new Sequence();
        StringBuilder builder = new StringBuilder("p");
        builder.append(sequence);
        if (!builder.toString().equals("pabc") || sequence.reads != 3 || sequence.lengths != 2) return 1;
        sequence.value.append('d');
        builder.append(sequence, 1, 4);
        if (!builder.toString().equals("pabcbcd") || sequence.reads != 6 || sequence.lengths != 3) return 2;
        StringBuffer buffer = new StringBuffer("q");
        buffer.append(sequence);
        if (!buffer.toString().equals("qabcd") || sequence.reads != 10 || sequence.lengths != 5) return 3;
        sequence.fail = true;
        try { builder.append(sequence); return 4; } catch (IllegalStateException expected) { }
        if (!builder.toString().equals("pabcbcd") || sequence.reads != 12 || sequence.lengths != 7) return 5;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
