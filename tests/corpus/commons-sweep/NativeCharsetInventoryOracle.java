import java.nio.charset.Charset;
public class NativeCharsetInventoryOracle {
    public static void main(String[] args) {
        if (!System.getProperty("java.version").equals("19.0.2")) throw new IllegalStateException("Pinned JDK19.0.2 required");
        int profiles = 0, aliases = 0;
        for (Charset value : Charset.availableCharsets().values()) {
            profiles++;
            System.out.printf("P\t%s\t%b\t%b\t%b\t%b\t%b%n", value.name(), value.canEncode(),
                value == Charset.forName(value.name()), value.name() == value.name(),
                value.name() == value.name().intern(), value.toString() == value.name());
            for (String alias : value.aliases()) {
                aliases++;
                Charset resolved = Charset.forName(alias);
                System.out.printf("A\t%s\t%s\t%b\t%b%n", alias, resolved.name(), resolved == value, Charset.isSupported(alias));
            }
        }
        if (profiles != 173 || aliases != 790) throw new IllegalStateException("Provider inventory changed");
    }
}
