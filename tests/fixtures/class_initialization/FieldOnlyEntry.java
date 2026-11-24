class FCounter { static int events; static int mark(int n){events=events*10+n;return n;} }
class FTarget { static int a=FCounter.mark(1); static int b=FCounter.mark(2); static int read(){return FCounter.events;} }
public class FieldOnlyEntry {public static int run(){return FTarget.read();} public static void main(String[]args){System.out.println(run()==12?0:1);}}
