class ACounter {static int events;static int mark(){events=events*10+2;return 0;}}
class ATarget {static{ACounter.events=ACounter.events*10+1;}ATarget(int ignored){}}
public class AllocationOrderEntry {public static int run(){ATarget ignored=new ATarget(ACounter.mark());return ACounter.events;}public static void main(String[]args){System.out.println(run()==12?0:1);}}
