public class NumericTextReentryProbe {
    static class Holder { Object value; }
    static class MutatingNumber extends Number {
        Holder holder;
        int calls;
        boolean nullText;
        MutatingNumber(Holder holder) { this.holder = holder; }
        public int intValue() { return 1; }
        public long longValue() { return 1L; }
        public float floatValue() { return 1.0f; }
        public double doubleValue() { return 1.0; }
        public String toString() {
            calls++;
            holder.value = null;
            return nullText ? null : "changed";
        }
    }
    static String fieldText(Holder holder) { return String.valueOf(holder.value); }
    public static int run() {
        Holder holder = new Holder();
        MutatingNumber owner = new MutatingNumber(holder);
        holder.value = owner;
        String text = fieldText(holder);
        if (!text.equals("changed") || owner.calls != 1 || holder.value != null) return 1;
        owner.nullText = true;
        holder.value = owner;
        if (fieldText(holder) != null || owner.calls != 2 || holder.value != null) return 2;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        System.out.println(result);
        if (result != 0) throw new AssertionError(result);
    }
}
