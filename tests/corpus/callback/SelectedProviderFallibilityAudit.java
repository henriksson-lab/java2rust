package selectedprovider;
public class SelectedProviderFallibilityAudit {
    static int read() {
        Character value = Character.valueOf('x');
        return value.charValue();
    }
    public static int run() { return read() == 'x' ? 0 : 1; }
    public static void main(String[] args) { System.out.println(run()); }
}
