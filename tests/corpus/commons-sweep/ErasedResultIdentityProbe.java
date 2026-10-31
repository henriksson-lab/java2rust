public class ErasedResultIdentityProbe {
    public static int run() {
        String value = new String("same");
        String different = new String("same");
        Object first = value;
        Object second = value;
        Object other = different;
        if (first != second || first == other) return 1;
        if (first != value || other != different) return 2;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
