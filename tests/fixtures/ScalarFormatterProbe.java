class ScalarFormatterProbe {
    public static void main(String[] args) { System.out.println(run()); }
    static int run() {
        String template="%2$s|%s|%<s|%s";
        if (!String.format(template,"a","b").equals("b|a|a|b")) return 1;
        Object[] values={"a","b"};
        if (!String.format(template,values).equals("b|a|a|b")) return 2;
        try { String.format("%<s",(Object[])null); return 3; }
        catch(java.util.MissingFormatArgumentException expected) { }
        return 0;
    }
}
