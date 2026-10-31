public class BuilderAppendStorageOracle {
    static class Target {
        final StringBuilder builder;
        final StringBuffer buffer;
        Target(boolean sync, String initial) {
            builder = sync ? null : new StringBuilder(initial);
            buffer = sync ? new StringBuffer(initial) : null;
        }
        void append(String value) { if (builder != null) builder.append(value); else buffer.append(value); }
        void ensure(int capacity) { if (builder != null) builder.ensureCapacity(capacity); else buffer.ensureCapacity(capacity); }
        int capacity() { return builder != null ? builder.capacity() : buffer.capacity(); }
        int length() { return builder != null ? builder.length() : buffer.length(); }
        String text() { return builder != null ? builder.toString() : buffer.toString(); }
        void read(CharSequence source) { if (builder != null) builder.append(source); else buffer.append(source); }
    }
    static class Sequence implements CharSequence {
        final String value;
        final Target target;
        final int action, fail;
        final StringBuilder trace = new StringBuilder();
        Sequence(String value, Target target, int action, int fail) {
            this.value = value; this.target = target; this.action = action; this.fail = fail;
        }
        public int length() { trace.append('L'); return value.length(); }
        public char charAt(int index) {
            trace.append('C').append(index);
            if (index == fail) throw new IllegalStateException("read");
            if (index == 1) {
                if (action == 1) target.append("!");
                if (action == 2) target.append("\u0100");
                if (action == 3) target.ensure(80);
                if (action == 4) target.append("0123456789012345678901234567890123456789");
            }
            return value.charAt(index);
        }
        public CharSequence subSequence(int start, int end) { return value.subSequence(start, end); }
        public String toString() { return value; }
    }
    static String hex(String value) {
        StringBuilder result = new StringBuilder();
        for (int i = 0; i < value.length(); i++) result.append(Integer.toHexString(value.charAt(i))).append(',');
        return result.toString();
    }
    public static void main(String[] args) {
        for (boolean sync : new boolean[] {false, true})
            for (String initial : new String[] {"p", "\u0100"})
                for (String input : new String[] {"abc", "a\u0100c", "\u0100bc"})
                    for (int action = 0; action < 5; action++)
                        for (int fail = -1; fail <= 2; fail++) {
                            Target target = new Target(sync, initial);
                            Sequence sequence = new Sequence(input, target, action, fail);
                            String status = "ok";
                            try { target.read(sequence); } catch (IllegalStateException ex) { status = "read"; }
                            System.out.println(sync + ":" + hex(initial) + ":" + hex(input) + ":" + action + ":" + fail
                                + ":" + status + ":" + target.length() + ":" + target.capacity() + ":" + hex(target.text()) + ":" + sequence.trace);
                        }
    }
}
