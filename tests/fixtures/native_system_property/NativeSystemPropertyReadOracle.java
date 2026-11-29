// Independent Java launcher only; the translated production probe is separate.
public class NativeSystemPropertyReadOracle {
    public static void main(String[] args) throws Exception {
        String expected = new String("/__declared_java_property__");
        String alternate = new String("alternate");
        System.setProperty("native.read.present", expected);
        System.setProperty("java.io.tmpdir", expected);
        System.setProperty("\uD800", expected);
        System.clearProperty("native.read.absent");
        System.out.println(NativeSystemPropertyReadProbe.run(expected, alternate));
    }
}
