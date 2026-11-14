import java.nio.charset.Charset;
import java.nio.file.Files;
import java.nio.file.Path;
public class EncoderPropertiesOracle {
    public static void main(String[] args) throws Exception {
        if (!System.getProperty("java.version").equals("19.0.2"))
            throw new IllegalStateException("Pinned JDK19.0.2 required");
        for (String line : Files.readAllLines(Path.of(args[0]))) {
            if (line.startsWith("#")) continue;
            String name=line.split("\t",-1)[0];
            Charset charset=Charset.forName(name);
            if (!charset.canEncode()) System.out.println(name+"\t-");
            else System.out.printf("%s\t%08x%n",name,
                Float.floatToRawIntBits(charset.newEncoder().maxBytesPerChar()));
        }
    }
}
