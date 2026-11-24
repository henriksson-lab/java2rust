class DTarget {static int a=DTarget.b;static int b=7;static{}}
public class DefaultEntry {public static int run(){return DTarget.a*10+DTarget.b;}public static void main(String[]args){System.out.println(run()==7?0:1);}}
