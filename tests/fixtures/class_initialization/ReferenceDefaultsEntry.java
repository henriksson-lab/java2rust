class PreparedReferences {
    static String first = readLater();
    static String later = "ready";
    static String readLater() { return later; }
}
public class ReferenceDefaultsEntry {
    public static int run() {
        return PreparedReferences.first == null && PreparedReferences.later.equals("ready") ? 1 : 0;
    }
    public static void main(String[] args) { System.out.println(run() == 1 ? 0 : 1); }
}
