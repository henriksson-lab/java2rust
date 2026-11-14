public class QualifiedSystemStreamsProbe {
    static class System {static int out;}
    static class PrintStream {int value;}
    public static int run(){
        java.io.PrintStream output=java.lang.System.out;
        java.io.PrintStream errors=java.lang.System.err;
        output.print("O");errors.print("E");
        System.out=7;
        PrintStream local=new PrintStream();local.value=9;
        return System.out==7&&local.value==9?0:1;
    }
    public static void main(String[] args){if(run()!=0)throw new AssertionError();}
}
