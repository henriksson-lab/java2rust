import java.util.LinkedHashMap;
import java.util.Map;
public class HeaderRecoveryEffectsAudit {
    static int reads;
    static String produce(String value, boolean fail) {
        reads++;
        if(fail)throw new IllegalStateException("producer");
        return value;
    }
    static int length(String value) { return value.length(); }
    public static int run() {
        reads=0;
        String original=new String("header");
        String header=produce(original,false);
        Map<String,Integer> map=new LinkedHashMap<>();
        if(header!=null) {
            map.put(header,Integer.valueOf(7));
            if(header!=original || reads!=1 || !map.containsKey(original))return 1;
            // A second Java use must not move the optional local into put.
            if(header.length()!=6)return 2;
        } else return 3;
        try { length(produce(null,false));return 4; }
        catch(NullPointerException expected) { if(reads!=2)return 5; }
        try { length(produce(null,true));return 6; }
        catch(IllegalStateException expected) {
            if(reads!=3 || !"producer".equals(expected.getMessage()))return 7;
        }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
