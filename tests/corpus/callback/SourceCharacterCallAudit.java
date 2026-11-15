package sourcecharacter;
class Character {
    int calls;
    boolean missing;
    String charValue() { calls++; return missing ? null : "source"; }
}
public class SourceCharacterCallAudit {
    static String read(Character value) { return value.charValue(); }
    public static int run() {
        Character value = new Character();
        if (!"source".equals(read(value)) || value.calls != 1) return 1;
        value.missing = true;
        if (read(value) != null || value.calls != 2) return 2;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
