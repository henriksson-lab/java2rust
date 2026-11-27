package refprobe;
public class ReferenceOracle {
    public static void main(String[] args) throws Exception {
        System.out.println("parse=" + RefProbe.parser().apply("17"));
        System.out.println("empty=" + RefProbe.empty().get().length());
        System.out.println("concat=" + RefProbe.concat("x").apply("y"));
        try { RefProbe.concat(null); throw new AssertionError("null accepted"); }
        catch (NullPointerException e) { System.out.println("null=" + e.getClass().getName()); }
        System.out.println("compare=" + RefProbe.compare().compare(3, 9));
        System.out.println("path=" + RefProbe.path().apply("a/b"));
        System.out.println("class=" + RefProbe.loader().apply("refprobe.RefProbe").getName());
        try { RefProbe.loader().apply("refprobe.Missing"); throw new AssertionError("class accepted"); }
        catch (ClassNotFoundException e) { System.out.println("missing=" + e.getMessage()); }
        RefProbe probe = new RefProbe(2);
        java.util.function.Consumer<String> consumer = probe.bound();
        consumer.accept("5"); consumer.accept("5");
        System.out.println("bound=" + probe.get());
    }
}
