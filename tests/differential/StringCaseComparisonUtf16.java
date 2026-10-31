public class StringCaseComparisonUtf16 {
    public static String run() {
        String[] samples = {
            "", "a", "A", "c", "aa", "yes", "YES",
            "\u03A3", "\u03C2", "\u03C3", "\u0130", "\u0131", "i", "i\u0307",
            "\u017F", "s", "\u00DF", "SS",
            "\uD801\uDC00", "\uD801\uDC28", "\uD801\uDC29",
            "\uD801", "\uD801x", "\uD800", "\uDC00", "\uD800\uDC00"
        };
        StringBuilder result = new StringBuilder();
        for (String left : samples) {
            for (String right : samples) {
                result.append(left.compareTo(right)).append(':');
                result.append(left.compareToIgnoreCase(right)).append(':');
                result.append(left.equalsIgnoreCase(right)).append(';');
            }
            result.append('\n');
        }
        return result.toString();
    }
    public static void main(String[] args) { System.out.println(run()); }
}
