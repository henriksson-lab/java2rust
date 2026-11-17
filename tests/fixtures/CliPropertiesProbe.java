import java.util.Properties;
import java.util.Enumeration;

public class CliPropertiesProbe {
    static int effects;
    static String fallback() { effects++; return "fallback"; }
    static Object effectValue() { effects++; return "value"; }
    static class Key {
        final Properties owner;
        final int id;
        int hashes;
        int equalities;
        int observed = -1;
        boolean failHash;
        boolean failEquals;
        Key(Properties owner, int id) { this.owner = owner; this.id = id; }
        public int hashCode() {
            hashes++;
            observed = owner.size();
            if (failHash) throw new IllegalStateException("hash");
            return 37;
        }
        public boolean equals(Object other) {
            equalities++;
            observed = owner.size();
            if (failEquals) throw new IllegalArgumentException("equals");
            return other instanceof Key && ((Key) other).id == id;
        }
    }
    public static int run() {
        Properties p = new Properties();
        String key = new String("k\ud800\udc00\udfff");
        String value = new String("v\ud800\udfff\udc00");
        p.put(key, value);
        String got = p.getProperty(key);
        if (got != value || got.length() != 4 || got.charAt(1) != '\ud800'
                || got.charAt(2) != '\udfff' || got.charAt(3) != '\udc00') return 1;
        Properties defaults = new Properties();
        String base = new String("base");
        defaults.put("key", base);
        Properties child = new Properties(defaults);
        child.put("key", Integer.valueOf(7));
        if (child.getProperty("key") != base || !Integer.valueOf(7).equals(child.get("key"))) return 2;
        defaults.setProperty("key", "changed");
        defaults.setProperty("later", "yes");
        if (!"changed".equals(child.getProperty("key")) || !"yes".equals(child.getProperty("later"))) return 3;
        child.setProperty("key", "own");
        effects = 0;
        if (!"own".equals(child.getProperty("key", fallback())) || effects != 1) return 4;
        effects = 0;
        boolean caught = false;
        try { child.getProperty(null, fallback()); } catch (NullPointerException expected) { caught = true; }
        if (!caught || effects != 1 || child.getProperty("absent", null) != null) return 5;
        Object previous = new Object();
        p.put("old", previous);
        String fresh = new String("fresh");
        if (p.setProperty("old", fresh) != previous || p.getProperty("old") != fresh) return 6;
        int size = p.size();
        effects = 0;
        caught = false;
        try { p.put(null, effectValue()); } catch (NullPointerException expected) { caught = true; }
        if (!caught || effects != 1 || p.size() != size) return 7;
        caught = false;
        try { p.put("null-value", null); } catch (NullPointerException expected) { caught = true; }
        if (!caught || p.containsKey("null-value")) return 8;
        Properties names = new Properties(defaults);
        names.put("key", Integer.valueOf(9));
        names.setProperty("own", "x");
        Enumeration<?> snapshot = names.propertyNames();
        names.setProperty("after", "new");
        int bits = 0;
        int count = 0;
        while (snapshot.hasMoreElements()) {
            String name = (String) snapshot.nextElement();
            if ("key".equals(name)) bits |= 1;
            if ("later".equals(name)) bits |= 2;
            if ("own".equals(name)) bits |= 4;
            count++;
        }
        if (bits != 7 || count != 3) return 9;
        Properties bad = new Properties();
        bad.put(Integer.valueOf(1), "x");
        caught = false;
        int reached = 0;
        try { Enumeration<?> enumeration = bad.propertyNames(); reached++; enumeration.hasMoreElements(); }
        catch (ClassCastException expected) { caught = true; }
        if (!caught || reached != 0) return 10;
        Properties badDefaults = new Properties(bad);
        caught = false;
        try { badDefaults.propertyNames(); } catch (ClassCastException expected) { caught = true; }
        if (!caught) return 11;
        String defaultKey = new String("duplicate");
        String childKey = new String("duplicate");
        Properties duplicateDefaults = new Properties();
        duplicateDefaults.put(defaultKey, "base");
        Properties duplicate = new Properties(duplicateDefaults);
        duplicate.put(childKey, "child");
        Enumeration<?> duplicateNames = duplicate.propertyNames();
        Object only = duplicateNames.nextElement();
        if (duplicateNames.hasMoreElements() || only != defaultKey || only == childKey) return 12;
        Enumeration<?> empty = new Properties().propertyNames();
        caught = false;
        try { empty.nextElement(); } catch (java.util.NoSuchElementException expected) { caught = true; }
        if (!caught) return 13;
        Properties reentrant = new Properties();
        Key a = new Key(reentrant, 1);
        Key b = new Key(reentrant, 1);
        reentrant.put(a, "one");
        Object prior = reentrant.put(b, "two");
        if (a.hashes != 1 || a.equalities != 0 || b.hashes != 1 || b.equalities != 1
                || a.observed != 0 || b.observed != 1 || !"one".equals(prior) || reentrant.size() != 1) return 14;
        Key hashThrow = new Key(reentrant, 2);
        hashThrow.failHash = true;
        caught = false;
        try { reentrant.put(hashThrow, "x"); } catch (IllegalStateException expected) { caught = true; }
        if (!caught || hashThrow.hashes != 1 || reentrant.size() != 1) return 15;
        Key equalsThrow = new Key(reentrant, 2);
        equalsThrow.failEquals = true;
        caught = false;
        try { reentrant.put(equalsThrow, "x"); } catch (IllegalArgumentException expected) { caught = true; }
        if (!caught || equalsThrow.hashes != 1 || equalsThrow.equalities != 1 || reentrant.size() != 1) return 16;
        return 0;
    }
    public static void main(String[] args) {
        int code = run();
        if (code != 0) throw new AssertionError(code);
        System.out.println(0);
    }
}
