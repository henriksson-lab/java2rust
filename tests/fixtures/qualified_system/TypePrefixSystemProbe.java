public class TypePrefixSystemProbe {
    static class Sink {int seen;void println(int value){seen+=value;}}
    static class java {static class lang {static class System {static Sink out=new Sink();}}}
    public static int run(){java.lang.System.out.println(7);return java.lang.System.out.seen==7?0:1;}
    public static void main(String[] args){if(run()!=0)throw new AssertionError();}
}
