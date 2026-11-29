public class NativeCharacterIdentifierProbe {
    static int calls;
    static char input(char value) { calls++; return value; }

    public static int run() {
        int count = 0;
        int hash = 0;
        for (int unit = 0; unit <= 65535; unit++) {
            boolean member = Character.isJavaIdentifierPart((char) unit);
            if (member) count++;
            hash = 31 * hash + (member ? 1 : 0);
            if (unit >= 0xD800 && unit <= 0xDFFF && member) return 1;
        }
        if (count != 50889 || hash != -374591403) return 2;
        calls = 0;
        if (!Character.isJavaIdentifierPart(input((char) 0x0300))) return 3;
        if (Character.isJavaIdentifierPart(input((char) 0xD800)) || calls != 2) return 4;
        if (!Character.isJavaIdentifierPart((char) 0) || Character.isJavaIdentifierPart((char) 9)) return 5;
        Character boxed = Character.valueOf((char) 0x20AC);
        if (!Character.isJavaIdentifierPart(boxed)) return 6;
        Character absent = null;
        try {
            Character.isJavaIdentifierPart(absent);
            return 7;
        } catch (NullPointerException expected) { }
        return calls == 2 ? 0 : 8;
    }
    public static void main(String[] args) {
        int code = run();
        if (code != 0) throw new AssertionError(code);
        System.out.println(0);
    }
}
