import java.util.HashMap;
import java.util.Map;
public class NullableMapQueryProbe {
    private final Map<String,String> values = new HashMap<>();
    public void put(String key, String value) { values.put(key,value); }
    public boolean has(String key) { return values.containsKey(key); }
    public String get(String key) { return values.get(key); }
    public String remove(String key) { return values.remove(key); }
    private static String clean(String key) { return key==null?null:key.trim(); }
    public boolean hasClean(String key) { return values.containsKey(clean(key)); }
    public static void main(String[] args) {
        NullableMapQueryProbe p=new NullableMapQueryProbe();
        p.put(null,"null-value"); p.put("x","value");
        if(!p.has(null)||!p.has("x")||p.has("missing"))throw new AssertionError(1);
        if(!"null-value".equals(p.get(null))||!"value".equals(p.get("x")))throw new AssertionError(2);
        if(!p.hasClean(null)||!p.hasClean(" x "))throw new AssertionError(3);
        if(!"null-value".equals(p.remove(null))||p.has(null))throw new AssertionError(4);
        if(!"value".equals(p.remove("x"))||p.has("x"))throw new AssertionError(5);
        System.out.println("0");
    }
}
