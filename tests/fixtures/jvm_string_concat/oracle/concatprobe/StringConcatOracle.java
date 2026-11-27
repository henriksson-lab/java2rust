package concatprobe;

public class StringConcatOracle {
    private static String hex(String value) {
        StringBuilder text = new StringBuilder();
        for (char unit : value.toCharArray()) text.append(String.format("%04x", (int) unit));
        return text.toString();
    }
    public static void main(String[] args) {
        StringConcatProbe probe = new StringConcatProbe();
        System.out.println("pair=" + hex(probe.pair("a", "b")));
        System.out.println("null-left=" + hex(probe.pair(null, "b")));
        System.out.println("null-both=" + hex(probe.pair(null, null)));
        System.out.println("utf16=" + hex(probe.pair("\u0000\ud800", "\udfffZ")));
        System.out.println("nested=" + hex(probe.nested("a", null, "c")));
        String empty = new String("");
        String fresh = probe.dynamicEmpty(empty);
        System.out.println("empty=" + hex(fresh) + ":" + (fresh != empty) + ":" + (fresh != probe.emptyLiteral()));
        String first = probe.pair("a", "b");
        String second = probe.pair("a", "b");
        System.out.println("fresh=" + first.equals(second) + ":" + (first != second) + ":" + (first != probe.constant()));
        System.out.println("constant=" + (probe.constant() == probe.constant()));
        probe.marks = 0;
        System.out.println("ordered=" + hex(probe.ordered(null, "b")) + ":" + probe.marks);
        RuntimeException failure = new IllegalStateException("retained");
        probe.failure = failure;
        for (int stage = 1; stage <= 3; stage++) {
            probe.marks = 0;
            probe.failAt = stage;
            try { probe.ordered("a", "b"); throw new AssertionError(); }
            catch (RuntimeException error) { System.out.println("throw-" + stage + "=" + (error == failure) + ":" + probe.marks); }
        }
        probe.marks = 0;
        probe.failAt = 2;
        probe.failure = null;
        try { probe.ordered("a", "b"); throw new AssertionError(); }
        catch (NullPointerException error) { System.out.println("throw-null=" + error.getClass().getName() + ":" + probe.marks); }
        ConcatMessage message = new ConcatMessage("prefix:", null);
        System.out.println("message=" + hex(message.getMessage()));
    }
}
