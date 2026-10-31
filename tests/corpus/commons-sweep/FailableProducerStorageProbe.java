public class FailableProducerStorageProbe {
    interface Producer<T, E extends Throwable> { T get(String input) throws E; }
    static class Holder {
        Producer<?, ?> value;
        Holder(Producer<?, ?> value) { this.value = value; }
        Producer<?, ?> get() { return value; }
    }
    static Producer<int[], java.io.IOException> array(int[] value, int[] calls) {
        return input -> { calls[0]++; return value; };
    }
    static Producer<String, java.io.IOException> nil(int[] calls) {
        return input -> {
            calls[0]++;
            if (input.equals("bad")) throw new java.io.IOException("null producer");
            return null;
        };
    }
    static Producer<String, java.io.IOException> absent() { return null; }
    static int[] readArray(Producer<?, ?> producer) throws Throwable { return (int[]) producer.get("ok"); }
    static String readNull(Producer<?, ?> producer) throws Throwable { return (String) producer.get("ok"); }
    @SuppressWarnings("unchecked")
    public static int run() throws Throwable {
        int[] value = new int[] {3};
        int[] calls = new int[] {0};
        Producer<int[], java.io.IOException> typed = array(value, calls);
        Producer<String, java.io.IOException> nullTyped = nil(calls);
        java.util.List<Producer<?, ?>> values = new java.util.ArrayList<>();
        values.add(typed);
        values.add(nullTyped);
        Holder holder = new Holder(values.get(0));
        if (holder.get() != typed || values.get(1) != nullTyped || calls[0] != 0) return 1;
        int[] alias = readArray(holder.get());
        if (alias != value || calls[0] != 1) return 2;
        alias[0] = 17;
        if (value[0] != 17 || readArray(values.get(0))[0] != 17 || calls[0] != 2) return 3;
        if (readNull(values.get(1)) != null || calls[0] != 3) return 4;
        Producer<Object, ?> object = (Producer<Object, ?>) values.get(1);
        if (calls[0] != 3 || object.get("ok") != null || calls[0] != 4) return 5;
        try { values.get(1).get("bad"); return 6; }
        catch (Throwable error) {
            if (!(error instanceof java.io.IOException) || !error.getMessage().equals("null producer") || calls[0] != 5) return 7;
        }
        if (readNull(values.get(1)) != null || calls[0] != 6) return 8;
        Holder empty = new Holder(absent());
        if (empty.get() != null) return 9;
        try { readNull(empty.get()); return 10; }
        catch (NullPointerException expected) {
            if (calls[0] != 6) return 11;
        }
        return 0;
    }
    public static void main(String[] args) throws Throwable { System.out.println(run()); }
}
