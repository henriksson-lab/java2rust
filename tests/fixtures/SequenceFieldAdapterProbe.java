public class SequenceFieldAdapterProbe {
    static CharSequence retained;
    final String value;
    public SequenceFieldAdapterProbe(String value) { this.value = value; }
    public CharSequence publish(boolean field) {
        CharSequence sequence;
        if (field) sequence = value;
        else sequence = "fallback";
        retained = sequence;
        return sequence;
    }
    public CharSequence local() { return value; }
    public static int run() {
        SequenceFieldAdapterProbe probe = new SequenceFieldAdapterProbe("\uD83D\uDE00x");
        if (probe.publish(true).length() != 3) return 1;
        if (retained.charAt(0) != '\uD83D') return 2;
        if (probe.publish(false).length() != 8) return 3;
        if (probe.local().charAt(2) != 'x') return 4;
        SequenceFieldAdapterProbe empty = new SequenceFieldAdapterProbe(null);
        if (empty.publish(true) != null) return 5;
        if (retained != null) return 6;
        if (empty.local() != null) return 7;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
