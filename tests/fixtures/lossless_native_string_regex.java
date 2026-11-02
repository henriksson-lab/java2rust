class LosslessNativeStringRegexProbe {
    static int order;
    static String receiver(boolean missing) { order = order * 10 + 1; return missing ? null : "aba"; }
    static String pattern(boolean invalid) { order = order * 10 + 2; return invalid ? "[" : "a"; }
    static String replacement(boolean missing) { order = order * 10 + 3; return missing ? null : "x"; }
    static class Shadow {
        String replaceAll(String pattern, String replacement) { return pattern + replacement; }
        boolean matches(String pattern) { return pattern == null; }
    }
    static class Pattern { static String marker() { return "source"; } }
    static int run() {
        if (!"cough".replaceAll("^cough", "cou2f").equals("cou2f")) return 1;
        if (!"mb".replaceAll("mb$", "m2").equals("m2")) return 2;
        if (!"aabb".replaceAll("[^a-z]", "").equals("aabb")) return 3;
        if (!"ssstt".replaceAll("s+", "S").equals("Stt")) return 4;
        if (!"aba".replaceFirst("a", "x").equals("xba")) return 5;
        if (!"aba".replaceAll("(a)", "$1$1").equals("aabaa")) return 6;
        if (!"123".matches("[0-9]+") || "x123".matches("[0-9]+")) return 7;
        String raw = new String(new char[]{'A', (char)0xd800, 'B', (char)0xdc00});
        String changed = raw.replaceAll("A", "Z");
        if (changed.length() != 4 || changed.charAt(1) != (char)0xd800 || changed.charAt(3) != (char)0xdc00) return 8;
        String replacement = new String(new char[]{(char)0xd800});
        if ("a".replaceAll("a", replacement).charAt(0) != (char)0xd800) return 9;
        if (raw.replaceAll("q", "x") != raw || raw.replaceFirst("q", "x") != raw) return 10;
        if ("abc".replaceAll("q", (String)null) != "abc") return 11;
        try { "abc".replaceFirst("q", (String)null); return 12; }
        catch (NullPointerException expected) {}
        order = 0;
        try { receiver(true).replaceAll(pattern(true), replacement(true)); return 13; }
        catch (NullPointerException expected) { if (order != 123) return 14; }
        order = 0;
        try { receiver(false).replaceAll(pattern(true), replacement(true)); return 15; }
        catch (java.util.regex.PatternSyntaxException expected) { if (order != 123) return 16; }
        order = 0;
        try { receiver(false).replaceAll((String)null, replacement(false)); return 17; }
        catch (NullPointerException expected) { if (order != 13) return 18; }
        try { "aba".replaceAll("a", (String)null); return 19; }
        catch (NullPointerException expected) {}
        if (!new Shadow().replaceAll("a", "b").equals("ab") || !new Shadow().matches(null)) return 20;
        if (!Pattern.marker().equals("source")) return 21;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
