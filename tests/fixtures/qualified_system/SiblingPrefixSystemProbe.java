public class SiblingPrefixSystemProbe {
    static class Sink {int seen;void println(int value){seen+=value;}}
    static class Sibling {static class java {static class lang {static class System {static Sink out=new Sink();}}}}
    public static int run(){java.lang.System.out.print("S");return Sibling.java.lang.System.out.seen==0?0:1;}
    public static void main(String[] args){if(run()!=0)throw new AssertionError();}
}
