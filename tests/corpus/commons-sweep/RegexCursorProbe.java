public class RegexCursorProbe {
    public static int run() {
        if (!"aaa".replaceAll("^a", "x").equals("xaa")) return 1;
        if (!"aaa".replaceAll("a$", "x").equals("aax")) return 2;
        if (!"ab".replaceAll("", "x").equals("xaxbx")) return 3;
        if (!"aaab".replaceAll("a*", "x").equals("xxbx")) return 4;
        if (!"aba".replaceAll("(a)", "$1$1").equals("aabaa")) return 5;
        if (!"aaa".replaceAll("^", "x").equals("xaaa")) return 6;
        if (!"aaa".replaceAll("$", "x").equals("aaax")) return 7;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
