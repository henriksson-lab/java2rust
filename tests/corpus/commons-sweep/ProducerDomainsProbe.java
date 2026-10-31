public class ProducerDomainsProbe {
    interface Plain<T> { T get(); }
    interface Reordered<E extends Throwable, T> { T apply(String input) throws E; }
    interface OptionalInput<T> { T apply(java.util.Optional<String> input); }
    interface Nullable<T> { T get(); }
    static Plain<Integer> plain() { return () -> 17; }
    static Reordered<java.io.IOException, String> reordered() {
        return input -> {
            if ("bad".equals(input)) throw new java.io.IOException("domain error");
            return input;
        };
    }
    static OptionalInput<Integer> optional() { return input -> input.isPresent() ? 1 : 0; }
    static Nullable<String> nullable() { return () -> null; }
    public static int run() throws java.io.IOException {
        if (plain().get() != 17) return 1;
        String value = new String("identity");
        if (reordered().apply(value) != value) return 2;
        try { reordered().apply("bad"); return 3; }
        catch (java.io.IOException error) {
            if (!error.getMessage().equals("domain error")) return 4;
        }
        if (optional().apply(java.util.Optional.empty()) != 0) return 5;
        if (optional().apply(java.util.Optional.of("value")) != 1) return 6;
        if (nullable().get() != null) return 7;
        return 0;
    }
    public static void main(String[] args) throws java.io.IOException { System.out.println(run()); }
}
