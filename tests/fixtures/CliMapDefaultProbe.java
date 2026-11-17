import java.util.*;

public class CliMapDefaultProbe {
    static final class Token {
        int state;
        Token(int value) { state = value; }
    }
    static Map<String, Token> shared;
    static Token fallback;
    static Token replacement;
    static int effects;
    static final RuntimeException MARKER = new RuntimeException("default-marker");
    static Map<String, Token> receiver() { effects = effects * 10 + 1; return shared; }
    static String key() { effects = effects * 10 + 2; return new String("hit"); }
    static Token ordinaryDefault() { effects = effects * 10 + 3; return fallback; }
    static Token replacingDefault() {
        effects = effects * 10 + 3;
        shared.put("hit", replacement);
        return fallback;
    }
    static Token reassigningDefault() {
        effects = effects * 10 + 3;
        shared = new HashMap<>();
        shared.put("hit", fallback);
        return fallback;
    }
    static Token throwingDefault() { effects = effects * 10 + 3; throw MARKER; }
    static <T> Token classQuery(Map<Class<?>, Token> map, Class<T> type, Token value) {
        return map.getOrDefault(type, value);
    }
    public static int run() {
        Token original = new Token(4);
        fallback = new Token(7);
        replacement = new Token(9);
        shared = new HashMap<>();
        shared.put("hit", original);
        effects = 0;
        if (receiver().getOrDefault(key(), ordinaryDefault()) != original || effects != 123) return 1;
        shared.put("nil", null);
        effects = 0;
        if (shared.getOrDefault("nil", ordinaryDefault()) != null || effects != 3) return 2;
        effects = 0;
        Token missing = shared.getOrDefault("absent", ordinaryDefault());
        if (missing != fallback || effects != 3) return 3;
        missing.state = 17;
        if (fallback.state != 17) return 4;
        effects = 0;
        if (receiver().getOrDefault(key(), replacingDefault()) != replacement || effects != 123) return 5;
        effects = 0;
        try { receiver().getOrDefault(key(), throwingDefault()); return 6; }
        catch (RuntimeException error) { if (error != MARKER) return 7; }
        if (effects != 123 || shared.get("hit") != replacement) return 8;
        effects = 0;
        if (receiver().getOrDefault(key(), reassigningDefault()) != replacement || effects != 123) return 16;
        if (shared.get("hit") != fallback) return 17;
        shared = null;
        effects = 0;
        try { receiver().getOrDefault(key(), ordinaryDefault()); return 9; }
        catch (NullPointerException expected) {}
        if (effects != 123) return 10;
        Map<Class<?>, Token> classes = new HashMap<>();
        classes.put(String.class, original);
        if (classQuery(classes, String.class, fallback) != original) return 11;
        if (classQuery(classes, Integer.class, fallback) != fallback) return 12;
        if (classQuery(classes, null, fallback) != fallback) return 13;
        classes.put(null, replacement);
        if (classQuery(classes, null, fallback) != replacement) return 14;
        classes.put(Integer.class, null);
        if (classQuery(classes, Integer.class, fallback) != null) return 15;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(0);
    }
}
