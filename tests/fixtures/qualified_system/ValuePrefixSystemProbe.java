public class ValuePrefixSystemProbe {
    static class Sink {int seen;void println(int value){seen+=value;}}
    static class Streams {Sink out=new Sink();}
    static class Lang {Streams System=new Streams();}
    static class Holder {Lang lang=new Lang();}
    public static int run(){
        Holder java=new Holder();
        java.lang.System.out.println(7);
        return java.lang.System.out.seen==7?0:1;
    }
    public static void main(String[] args){if(run()!=0)throw new AssertionError();}
}
