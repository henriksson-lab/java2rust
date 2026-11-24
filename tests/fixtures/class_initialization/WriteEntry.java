class WCounter {static int events;}
class WTarget {static int value;static{WCounter.events=1;}}
public class WriteEntry {public static int run(){WTarget.value=9;return WCounter.events;}public static void main(String[]args){System.out.println(run()==1?0:1);}}
