public class CliStringNullableStagingProbe {
    boolean cut;
    String last;
    void sink(String value) {last=value;}
    void stage(int index,String token) {sink(cut && index>1 ? token.substring(index) : token);}
    public static void main(String[] args) {
        CliStringNullableStagingProbe probe=new CliStringNullableStagingProbe();
        String token=new String("--tail");
        probe.stage(2,token);if(probe.last!=token)throw new AssertionError();
        probe.stage(2,null);if(probe.last!=null)throw new AssertionError();
        probe.cut=true;probe.stage(2,token);if(!probe.last.equals("tail"))throw new AssertionError();
        try {probe.stage(2,null);throw new AssertionError();}catch(NullPointerException expected){}
        System.out.println(0);
    }
}
