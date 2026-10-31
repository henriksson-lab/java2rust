import java.lang.reflect.*;
import java.util.*;
import java.util.regex.Pattern;
import org.apache.commons.codec.language.bm.*;
public class GenerateJavaCodecRegexInventory {
    static final IdentityHashMap<Object, Boolean> seen = new IdentityHashMap<>();
    static final TreeMap<String, Integer> patterns = new TreeMap<>();
    static void walk(Object value) throws Exception {
        if (value == null || seen.put(value, true) != null) return;
        if (value instanceof Pattern) {
            Pattern pattern = (Pattern)value;
            String key = pattern.flags() + "\t" + pattern.pattern().replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n").replace("\r", "\\r");
            patterns.put(key, patterns.getOrDefault(key, 0) + 1);
            return;
        }
        if (value instanceof Map) { for(Object item: ((Map<?,?>)value).values()) walk(item); return; }
        if (value instanceof Iterable) { for(Object item: (Iterable<?>)value) walk(item); return; }
        Class<?> type = value.getClass();
        if (!type.getName().startsWith("org.apache.commons.codec.language.bm.") || type.isEnum()) return;
        for (Class<?> owner = type; owner != Object.class; owner=owner.getSuperclass()) {
            for (Field field: owner.getDeclaredFields()) {
                if (Modifier.isStatic(field.getModifiers()) || field.getType().isPrimitive()) continue;
                field.setAccessible(true); walk(field.get(value));
            }
        }
    }
    public static void main(String[] args) throws Exception {
        for (NameType type: NameType.values()) walk(Lang.instance(type));
        Field rules = Rule.class.getDeclaredField("RULES"); rules.setAccessible(true); walk(rules.get(null));
        if(args.length>0) {
            for(String name: new String[]{"org.apache.commons.codec.digest.Sha2Crypt", "org.apache.commons.codec.digest.UnixCrypt", "org.apache.commons.codec.language.Nysiis"}) {
                Class<?> type=Class.forName(name);
                for(Field field:type.getDeclaredFields()) if(Modifier.isStatic(field.getModifiers()) && field.getType()==Pattern.class) {
                    field.setAccessible(true); walk(field.get(null));
                }
            }
        }
        System.out.println("count\tflags\tpattern");
        for (Map.Entry<String,Integer> pattern: patterns.entrySet()) System.out.println(pattern.getValue()+"\t"+pattern.getKey());
    }
}
