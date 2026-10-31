package sweep.appendable;
import java.io.IOException;

class AppendBase {
    final StringBuilder text = new StringBuilder();
    int calls;
    public Appendable append(CharSequence value) throws IOException { calls++; text.append(value); return new StringBuilder(); }
    public Appendable append(char value) throws IOException { calls++; text.append(value); return new StringBuilder(); }
    public Appendable append(CharSequence value, int start, int end) throws IOException { calls++; text.append(value, start, end); return new StringBuilder(); }
}
class AppendChild extends AppendBase implements Appendable { }
class GenericAppendSink<T> implements Appendable {
    final T token;
    final StringBuilder text = new StringBuilder();
    GenericAppendSink(T value) { token = value; }
    public GenericAppendSink<T> append(CharSequence value) { text.append(value); return this; }
    public GenericAppendSink<T> append(char value) { text.append(value); return this; }
    public GenericAppendSink<T> append(CharSequence value, int start, int end) { text.append(value, start, end); return this; }
}
public class AppendableInheritanceProbe {
    static <A extends Appendable> A use(A sink) throws IOException { sink.append(null).append('!'); return sink; }
    public static int run() throws IOException {
        AppendChild child = new AppendChild();
        if (use(child) != child || child.calls != 1 || !"null".equals(child.text.toString())) return 1;
        Appendable view = child;
        if (view.append(null, 1, 3) == null || child.calls != 2 || !"nullul".equals(child.text.toString())) return 2;
        Object token = new Object();
        GenericAppendSink<Object> generic = new GenericAppendSink<>(token);
        Appendable escaped = use(generic);
        if (escaped != generic || generic.token != token || !"null!".equals(generic.text.toString())) return 3;
        escaped.append(null, 1, 3);
        if (!"null!ul".equals(generic.text.toString())) return 4;
        return 0;
    }
    public static void main(String[] args) throws IOException { System.out.println(run()); }
}
