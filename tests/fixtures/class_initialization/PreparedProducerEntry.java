import java.util.HashMap;
import java.util.Map;
interface PreparedProducer<T,E extends Throwable> {
    int[] CALLS = {0};
    PreparedProducer<Object,RuntimeException> FIRST = text -> { CALLS[0]++; return text; };
    PreparedProducer<Integer,NumberFormatException> NUMBER = text -> { CALLS[0]++; return Integer.valueOf(text); };
    PreparedProducer<Object,RuntimeException> EMPTY = text -> { CALLS[0]++; return null; };
    T apply(String text) throws E;
}
public class PreparedProducerEntry {
    public static int run() {
        Map<String,PreparedProducer<?,? extends Throwable>> values = new HashMap<>();
        values.put("number", PreparedProducer.NUMBER);
        values.put("first", PreparedProducer.FIRST);
        values.put("empty", PreparedProducer.EMPTY);
        if (values.get("number") != PreparedProducer.NUMBER) return 1;
        if (values.get("first") != PreparedProducer.FIRST) return 2;
        if (values.get("empty") != PreparedProducer.EMPTY) return 3;
        return PreparedProducer.CALLS[0];
    }
    public static void main(String[] args) { System.out.println(run()); }
}
