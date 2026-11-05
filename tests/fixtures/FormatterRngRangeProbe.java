package org.apache.commons.rng;
public class FormatterRngRangeProbe {
    static final class Counter implements UniformRandomProvider {
        int draws;
        public long nextLong(){draws++;return 42L;}
    }
    public static int run(){
        Counter counter=new Counter();
        UniformRandomProvider source=counter;
        byte[] values={11,22,33};
        int[] starts={-1,0,2,Integer.MAX_VALUE};
        int[] sizes={1,-1,2,Integer.MAX_VALUE};
        String[] messages={
            "Range [-1, -1 + 1) out of bounds for length 3",
            "Range [0, 0 + -1) out of bounds for length 3",
            "Range [2, 2 + 2) out of bounds for length 3",
            "Range [2147483647, 2147483647 + 2147483647) out of bounds for length 3"
        };
        for(int index=0;index<starts.length;index++){
            try {source.nextBytes(values,starts[index],sizes[index]);return 1;}
            catch(IndexOutOfBoundsException expected){
                if(!expected.getClass().getName().equals("java.lang.IndexOutOfBoundsException"))return 2;
                if(!expected.getMessage().equals(messages[index]))return 3;
            }
            if(counter.draws!=0)return 4;
            if(values[0]!=11||values[1]!=22||values[2]!=33)return 5;
        }
        return 0;
    }
    public static void main(String[] args){System.out.println(run());}
}
