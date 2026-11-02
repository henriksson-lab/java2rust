public class ConditionalBranchReuseGuardsProbe {
    static int effects;
    static String fresh() { effects++; return new String("fresh"); }
    static void require(boolean value) { if (!value) throw new AssertionError(); }
    static void check(boolean pick, boolean absent) {
        String token = absent ? null : new String("tail");
        effects = 0;
        String selected = pick ? token : fresh();
        require(effects == (pick ? 0 : 1));
        if (pick) require(selected == token);
        if (token != null) require(token.length() == 4);
        else require(token == null);

        int[] values = {1};
        int[] selectedArray = pick ? values : new int[] {2};
        selectedArray[0] = 9;
        require(values[0] == (pick ? 9 : 1));
        require(selectedArray[0] == 9);

        int source = 7;
        int copied = pick ? source : 3;
        source++;
        require(source == 8 && copied == (pick ? 7 : 3));

        String owned = new String("tail");
        String fallible = pick ? owned : owned.substring(1);
        require(owned.length() == 4);
        if (pick) require(fallible == owned);
        else require(fallible.equals("ail"));
    }
    public static void main(String[] args) {
        check(true, false);
        check(false, false);
        check(true, true);
        check(false, true);
        System.out.println(0);
    }
}
