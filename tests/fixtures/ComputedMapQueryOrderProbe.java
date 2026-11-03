import java.util.HashMap;
import java.util.Map;
public class ComputedMapQueryOrderProbe {
    static Map<String,String> values = new HashMap<>();
    static int trace;
    static String query(String key) { trace=trace*10+1; return key; }
    static String failing() { trace=trace*10+2; throw new IllegalArgumentException("query"); }
    static String rebind() { trace=trace*10+3; values=new HashMap<>(); return null; }
    static boolean contains(Map<String,String> map,String key) { return map.containsKey(query(key)); }
    static String get(Map<String,String> map,String key) { return map.get(query(key)); }
    static String remove(Map<String,String> map,String key) { return map.remove(query(key)); }
    public static void main(String[] args) {
        values.put(null,"v"); trace=0;
        if(!contains(values,null)||trace!=1)throw new AssertionError(1);
        if(!"v".equals(get(values,null))||trace!=11)throw new AssertionError(2);
        if(!"v".equals(remove(values,null))||trace!=111)throw new AssertionError(3);
        Map<String,String> absent=null; trace=0;
        try { contains(absent,null); throw new AssertionError(4); }
        catch(NullPointerException expected) { if(trace!=1)throw new AssertionError(5); }
        trace=0;
        try { absent.containsKey(failing()); throw new AssertionError(6); }
        catch(IllegalArgumentException expected) { if(trace!=2)throw new AssertionError(7); }
        values.put(null,"kept"); trace=0;
        if(!values.containsKey(rebind())||trace!=3||values.containsKey(null))throw new AssertionError(8);
        System.out.println("0");
    }
}
