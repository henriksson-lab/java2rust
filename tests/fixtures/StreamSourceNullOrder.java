import java.util.*;
import java.util.stream.Stream;
public class StreamSourceNullOrder {
    static int effects;
    static Comparator<Integer> create() { effects++; return (a,b) -> 0; }
    static int collection_case() { List<Integer> values=null; return values.stream().max(create()).orElse(0); }
    static int stream_case() { Stream<Integer> values=null; return values.max(create()).orElse(0); }
    static int run() {
        effects=0;
        try {collection_case();return 1;} catch(NullPointerException expected) {}
        if(effects!=0)return 2;
        try {stream_case();return 3;} catch(NullPointerException expected) {}
        return effects==1?0:4;
    }
    public static void main(String[] args) {
        int observed=run();
        if(observed!=0)throw new AssertionError(observed);
        System.out.println(0);
    }
}
