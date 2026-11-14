public class LocalPrefixSystemProbe {
    static class Sink {int seen;void println(int value){seen+=value;}}
    public static int run(){
        java.lang.System.out.print("B");
        {
            class java {static class lang {static class System {static Sink out=new Sink();}}}
            java.lang.System.out.println(7);
            if(java.lang.System.out.seen!=7)return 1;
        }
        java.lang.System.out.print("A");
        return 0;
    }
    public static void main(String[] args){if(run()!=0)throw new AssertionError();}
}
