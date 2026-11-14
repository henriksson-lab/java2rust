import java.io.FileOutputStream;
import java.io.FileNotFoundException;
public class FileOutputConstructorProbe {
    public static int run() {
        try {
            FileOutputStream stream = new FileOutputStream("native-writer-missing-parent/stream.bin");
            return 1;
        } catch (FileNotFoundException expected) { return 0; }
    }
    public static void main(String[] args) { System.out.println(run()); }
}
