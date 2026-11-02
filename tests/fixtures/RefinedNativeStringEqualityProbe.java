public class RefinedNativeStringEqualityProbe {
    static String saved;
    static int effects;
    String token;

    static boolean owned(String value) {
        saved=value;
        if(value!=null) {
            boolean equal="--".equals(value);
            if(saved!=value) throw new AssertionError("argument identity");
            return equal;
        }
        return false;
    }
    static boolean receiver(String value) {
        if(value!=null) return value.equals("--");
        return false;
    }
    boolean field() {
        if(token!=null) return "--".equals(token);
        return false;
    }
    boolean shadow() {
        String token=this.token;
        if(token!=null) return "--".equals(token);
        return false;
    }
    static String mark() {effects++;return "--";}
    static String fail() {effects++;throw new IllegalStateException("argument");}
    static void require(boolean value) {if(!value)throw new AssertionError();}
    public static void main(String[] args) {
        String original=new String("--");
        require(owned(original));require(saved==original);
        require(!owned(null));require(saved==null);
        require(!owned("-"));require(owned(original));
        require(receiver(original));require(!receiver("-"));require(!receiver(null));
        RefinedNativeStringEqualityProbe probe=new RefinedNativeStringEqualityProbe();
        require(!probe.field());require(!probe.shadow());
        probe.token=original;require(probe.field());require(probe.shadow());
        require(probe.token==original);
        require(!original.equals(null));
        String absent=null;
        try {absent.equals(mark());throw new AssertionError();}
        catch(NullPointerException expected) {require(effects==1);}
        try {absent.equals(fail());throw new AssertionError();}
        catch(IllegalStateException expected) {require(effects==2);}
        System.out.println(0);
    }
}
