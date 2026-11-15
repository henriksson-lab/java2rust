package boxedcharacter;
public class NativeCharacterCallAudit {
    static int pick(char value) { return value; }
    static int pick(Character value) { return -1; }
    static boolean line(char value) { return value == '\r' || value == '\n'; }
    static boolean line(Character value) { return value != null && line(value.charValue()); }
    public static int run() {
        Character surrogate = Character.valueOf((char) 0xd800);
        if (pick(surrogate.charValue()) != 0xd800) return 1;
        if (!line(Character.valueOf('\r')) || line(Character.valueOf('x'))) return 2;
        if (line((Character) null)) return 3;
        try {
            Character missing = null;
            pick(missing.charValue());
            return 4;
        } catch (NullPointerException expected) {
            return 0;
        }
    }
    public static void main(String[] args) { System.out.println(run()); }
}
