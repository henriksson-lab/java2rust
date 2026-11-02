import java.math.BigInteger;
import java.math.BigDecimal;
class MappedNumericOperandProbe {
    static int trace;
    BigInteger integer;
    BigDecimal decimal;
    MappedNumericOperandProbe(BigInteger integer, BigDecimal decimal) { this.integer=integer; this.decimal=decimal; }
    static java.math.BigInteger integerValue(BigInteger value) { return value; }
    static java.math.BigDecimal decimalValue(BigDecimal value) { return value; }
    static BigInteger markInteger(int digit, BigInteger value) { trace=trace*10+digit; return value; }
    static BigDecimal markDecimal(int digit, BigDecimal value) { trace=trace*10+digit; return value; }
    static BigInteger failInteger() { trace=trace*10+4; throw new IllegalStateException("argument"); }
    static BigDecimal failDecimal() { trace=trace*10+5; throw new IllegalStateException("argument"); }
    static BigInteger clearInteger(MappedNumericOperandProbe owner, BigInteger value) { owner.integer=null; return value; }
    static BigDecimal clearDecimal(MappedNumericOperandProbe owner, BigDecimal value) { owner.decimal=null; return value; }
    static int run() {
        BigInteger a=new BigInteger("17"); java.math.BigInteger b=new java.math.BigInteger("5");
        if(a.add(b).intValue()!=22 || b.add(a).intValue()!=22) return 1;
        if(a.subtract(b).intValue()!=12 || a.multiply(b).intValue()!=85) return 2;
        if(a.gcd(b).intValue()!=1 || a.compareTo(b)<=0) return 3;
        BigInteger saved=a; if(integerValue(a)!=saved || a!=saved) return 4;
        BigDecimal x=new BigDecimal("1.25"); java.math.BigDecimal y=new java.math.BigDecimal("2.50");
        if(x.add(y).doubleValue()!=3.75 || y.add(x).doubleValue()!=3.75) return 5;
        if(y.subtract(x).doubleValue()!=1.25) return 6;
        BigDecimal decimalSaved=x; if(decimalValue(x)!=decimalSaved || x!=decimalSaved) return 7;
        MappedNumericOperandProbe owner=new MappedNumericOperandProbe(a,x);
        if(owner.integer.add(b).intValue()!=22 || owner.decimal.add(y).doubleValue()!=3.75) return 8;
        if(owner.integer!=saved || owner.decimal!=decimalSaved) return 9;
        trace=0; if(markInteger(1,a).add(markInteger(2,b)).intValue()!=22 || trace!=12) return 10;
        trace=0; if(markDecimal(2,x).add(markDecimal(3,y)).doubleValue()!=3.75 || trace!=23) return 11;
        BigInteger absentInteger=null; trace=0;
        try { absentInteger.add(markInteger(3,b)); return 12; } catch(NullPointerException expected) {}
        if(trace!=3) return 13;
        try { absentInteger.add(failInteger()); return 14; } catch(IllegalStateException expected) {}
        if(trace!=34) return 15;
        BigDecimal absentDecimal=null; trace=0;
        try { absentDecimal.add(markDecimal(4,y)); return 16; } catch(NullPointerException expected) {}
        if(trace!=4) return 17;
        try { absentDecimal.add(failDecimal()); return 18; } catch(IllegalStateException expected) {}
        if(trace!=45) return 19;
        try { a.add(absentInteger); return 20; } catch(NullPointerException expected) {}
        try { x.add(absentDecimal); return 21; } catch(NullPointerException expected) {}
        if(owner.integer.add(clearInteger(owner,b)).intValue()!=22 || owner.integer!=null) return 22;
        if(owner.decimal.add(clearDecimal(owner,y)).doubleValue()!=3.75 || owner.decimal!=null) return 23;
        if(saved.intValue()!=17 || decimalSaved.doubleValue()!=1.25) return 24;
        return 0;
    }
    public static void main(String[] args) { int result=run(); if(result!=0)throw new AssertionError(result); System.out.println(0); }
}
