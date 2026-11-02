public class CliStringBoundaryProbe {
    private String last;
    private int writes;
    private static int effects;

    boolean refinedEquals(String token) {
        if (token != null) {
            if ("--".equals(token)) return true;
            if ("-".equals(token)) return false;
        }
        return false;
    }
    void sink(String value) { last=value;writes++; }
    void stagedBorrow(boolean cut, String token) {
        sink(cut ? token.substring(1) : token);
    }
    static boolean liveConditional(String token, int pos) {
        if (token == null) return false;
        String head=pos == -1 ? token : token.substring(0,pos);
        return head.length()>0 && token.startsWith("-");
    }
    static String conditionalCollection(String token, int pos) {
        String opt=pos == -1 ? token : token.substring(0,pos);
        return opt + token.substring(0,1);
    }
    static String mark(String text, int digit) { effects=effects*10+digit;return text; }
    void two(String a, String b) { last=a+b;writes++; }
    static void require(boolean value, String label) {
        if(!value) throw new AssertionError(label);
    }
    public static void main(String[] args) {
        CliStringBoundaryProbe probe=new CliStringBoundaryProbe();
        require(!probe.refinedEquals(null),"null equality");
        require(probe.refinedEquals("--"),"present equality");
        require(!probe.refinedEquals("-"),"other equality");
        require(!probe.refinedEquals("x"),"unequal");
        String original=new String("tail");
        probe.stagedBorrow(false,original);
        require(probe.last==original && probe.writes==1,"canonical borrowed reference");
        probe.stagedBorrow(true,"-tail");
        require(probe.last.equals("tail") && probe.writes==2,"substring");
        try { probe.stagedBorrow(true,null);throw new AssertionError("missing argument error"); }
        catch(NullPointerException expected) { require(probe.writes==2,"argument before body"); }
        effects=0;
        CliStringBoundaryProbe absent=null;
        try { absent.two(mark("a",1),mark("b",2));throw new AssertionError("missing receiver error"); }
        catch(NullPointerException expected) { require(effects==12,"arguments before receiver check"); }
        require(liveConditional("--x",-1),"live token original branch");
        require(liveConditional("-x",1),"live token substring branch");
        require(conditionalCollection("-a",-1).equals("-a-"),"second live branch");
        probe.stagedBorrow(false,"A\ud800B");
        require(probe.last.length()==3 && probe.last.charAt(1)=='\ud800',"lossless UTF16 header");
        System.out.println(0);
    }
}
