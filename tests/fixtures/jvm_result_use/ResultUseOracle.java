import java.util.List;

/** Independent oracle; never included in the generated runtime classpath. */
@SuppressWarnings({"rawtypes", "unchecked"})
public class ResultUseOracle {
    private interface Action { Object run(); }
    private static String failure(Action action, boolean message) {
        try { action.run(); throw new AssertionError("expected failure"); }
        catch (RuntimeException error) {
            return error.getClass().getName() + (message ? ":" + error.getMessage() : "");
        }
    }
    public static void main(String[] args) {
        ResultUseProbe probe = new ResultUseProbe();
        List strings = probe.rawStrings(), nodes = probe.rawNodes();
        String first = new String("alpha");
        SourcePayload payload = new SourcePayload();
        strings.add(first); nodes.add(payload);
        Object kept = probe.wide();
        System.out.println("valid=" + (kept == first) + ":" + (probe.serial() == first) + ":" + (probe.narrow() == first) + ":" + probe.length() + ":" + probe.same(first));
        System.out.println("getClass=" + (probe.actualClass() == String.class));
        String[] seed = new String[2], array = probe.array(seed);
        System.out.println("string-array=" + (array == seed) + ":" + (array[0] == first) + ":" + (array[1] == null));
        String[] shortSeed = new String[0], fresh = probe.array(shortSeed);
        System.out.println("string-array-new=" + (fresh == shortSeed) + ":" + (fresh[0] == first) + ":" + fresh.length);
        System.out.println("node=" + (probe.node() == payload) + ":" + (probe.node().getClass() == SourcePayload.class));
        System.out.println("node-class=" + (probe.nodeClass() == SourcePayload.class));
        SourcePayload[] nodeSeed = new SourcePayload[2], nodeArray = probe.nodeArray(nodeSeed);
        System.out.println("node-array=" + (nodeArray == nodeSeed) + ":" + (nodeArray[0] == payload) + ":" + (nodeArray[1] == null));
        String second = new String("second");
        strings.set(0, second);
        System.out.println("live-replacement=" + (probe.narrow() == second) + ":" + (kept == first));
        strings.set(0, null); nodes.set(0, null);
        System.out.println("null=" + (probe.wide() == null) + ":" + (probe.serial() == null) + ":" + (probe.narrow() == null) + ":" + (probe.node() == null));
        System.out.println("null-length=" + failure(() -> probe.length(), false));
        System.out.println("null-store=" + failure(() -> { probe.store(null); return null; }, false));
        Integer wrong = Integer.valueOf(42);
        strings.set(0, wrong); nodes.set(0, wrong);
        System.out.println("wide-wrong=" + (probe.wide() == wrong) + ":" + (probe.serial() == wrong));
        System.out.println("wrong-equality=" + probe.same(wrong));
        System.out.println("serial-local=" + probe.serialSame(wrong));
        strings.set(0, payload);
        System.out.println("nonserial-local=" + failure(() -> probe.serialSame(payload), false));
        strings.set(0, wrong);
        System.out.println("wrong-string=" + failure(() -> probe.narrow(), true));
        System.out.println("wrong-class=" + failure(() -> probe.actualClass(), false));
        System.out.println("wrong-length=" + failure(() -> probe.length(), false));
        System.out.println("wrong-store=" + failure(() -> { probe.store(null); return null; }, false));
        System.out.println("wrong-node=" + failure(() -> probe.node(), false));
        System.out.println("wrong-node-class=" + failure(() -> probe.nodeClass(), false));
        System.out.println("wrong-string-array=" + failure(() -> probe.array(shortSeed), false));
        System.out.println("wrong-node-array=" + failure(() -> probe.nodeArray(new SourcePayload[0]), false));
        System.out.println("arrays-null-seed=" + failure(() -> probe.array(null), false));
        strings.clear(); nodes.clear();
        SourcePayload[] emptyNodes = new SourcePayload[0];
        System.out.println("empty-arrays=" + (probe.array(shortSeed) == shortSeed) + ":" + (probe.nodeArray(emptyNodes) == emptyNodes));
    }
}
