import java.math.BigDecimal;
import java.math.RoundingMode;
public class OwnedOptionalRoundingModeProbe {
    static int trace;
    static int scale() { trace=trace*10+1; return 1; }
    static RoundingMode mode(RoundingMode value) { trace=trace*10+2; return value; }
    static BigDecimal receiver(BigDecimal value) { trace=trace*10+3; return value; }
    static class Holder {
        RoundingMode value;
        Holder(RoundingMode value) { this.value=value; }
    }
    static double parameter(RoundingMode value) {
        return new BigDecimal("1.25").setScale(scale(),value).doubleValue();
    }
    static double local(RoundingMode value) {
        RoundingMode chosen=value;
        double result=new BigDecimal("1.25").setScale(scale(),chosen).doubleValue();
        if(chosen!=value)throw new AssertionError("enum alias");
        return result;
    }
    static double field(Holder holder) {
        return new BigDecimal("1.25").setScale(scale(),holder.value).doubleValue();
    }
    static double divide(RoundingMode value) {
        return new BigDecimal("1.25").divide(new BigDecimal("1"),scale(),value).doubleValue();
    }
    public static int run() {
        trace=0;if(parameter(RoundingMode.HALF_UP)!=1.3 || trace!=1)return 1;
        trace=0;if(local(RoundingMode.HALF_DOWN)!=1.2 || trace!=1)return 2;
        Holder holder=new Holder(RoundingMode.DOWN);
        trace=0;if(field(holder)!=1.2 || trace!=1)return 3;
        trace=0;try{parameter(null);return 4;}catch(NullPointerException expected){}if(trace!=1)return 5;
        trace=0;try{local(null);return 6;}catch(NullPointerException expected){}if(trace!=1)return 7;
        holder.value=null;
        trace=0;try{field(holder);return 8;}catch(NullPointerException expected){}if(trace!=1)return 9;
        trace=0;if(divide(RoundingMode.DOWN)!=1.2 || trace!=1)return 10;
        trace=0;try{divide(null);return 11;}catch(NullPointerException expected){}if(trace!=1)return 12;
        trace=0;try{parameter(RoundingMode.UNNECESSARY);return 13;}catch(ArithmeticException expected){}if(trace!=1)return 14;
        trace=0;
        try{receiver(null).setScale(scale(),mode(RoundingMode.DOWN));return 15;}catch(NullPointerException expected){}
        if(trace!=312)return 16;
        trace=0;
        try{new BigDecimal("invalid").setScale(scale(),mode(null));return 17;}catch(NumberFormatException expected){}
        if(trace!=0)return 18;
        trace=0;
        if(receiver(new BigDecimal("1.25")).setScale(scale(),mode(RoundingMode.DOWN)).doubleValue()!=1.2 || trace!=312)return 19;
        return 0;
    }
    public static void main(String[] args){System.out.println(run());}
}
