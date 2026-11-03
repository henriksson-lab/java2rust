public class NegativeSizeMessageProbe {
    static int effects;
    static int dimension(int digit,int value){effects=effects*10+digit;return value;}
    static String one(int value){
        try{int[] unused=new int[dimension(1,value)];return "none";}
        catch(NegativeArraySizeException error){return error.getMessage();}
    }
    static String two(int first,int second){
        try{int[][] unused=new int[dimension(1,first)][dimension(2,second)];return "none";}
        catch(NegativeArraySizeException error){return error.getMessage();}
    }
    static void check(boolean value,int code){if(!value)throw new AssertionError(code);}
    public static void main(String[] args){
        effects=0;check(one(-1).equals("-1")&&effects==1,1);
        effects=0;check(one(-7).equals("-7")&&effects==1,2);
        effects=0;check(one(0).equals("none")&&effects==1,3);
        effects=0;check(two(-1,-2).equals("-1")&&effects==12,4);
        effects=0;check(two(0,-2).equals("-2")&&effects==12,5);
        effects=0;check(two(2,-7).equals("-7")&&effects==12,6);
        effects=0;check(two(-42,0).equals("-42")&&effects==12,7);
        effects=0;check(two(0,2).equals("none")&&effects==12,8);
        System.out.println("0");
    }
}
