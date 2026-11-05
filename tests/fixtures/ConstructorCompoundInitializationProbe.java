public class ConstructorCompoundInitializationProbe {
    static int trace, initializerCalls;
    static int initialize(int digit){initializerCalls++;trace=trace*10+digit;return 7;}
    static class NestedValue {
        int x=ConstructorCompoundInitializationProbe.initialize(1);
        int seen=ConstructorCompoundInitializationProbe.initialize(2);
        int observed;
        NestedValue(){this.seen=(this.x+=1);this.x=5;this.observed=trace;}
    }
    static class DirectValue {
        int x=ConstructorCompoundInitializationProbe.initialize(3);
        int seen=ConstructorCompoundInitializationProbe.initialize(4);
        DirectValue(){this.x+=1;this.seen=this.x;this.x=5;}
    }
    static class BareValue {
        int x=ConstructorCompoundInitializationProbe.initialize(5);
        int seen=ConstructorCompoundInitializationProbe.initialize(6);
        BareValue(){seen=(x+=1);x=5;}
    }
    static void row(java.lang.String name,boolean pass){System.out.println(name+":"+pass);if(!pass)throw new AssertionError(name);}
    public static void main(java.lang.String[] args){
        trace=0;initializerCalls=0;
        NestedValue nested=new NestedValue();
        row("nested-value-keeps-initializer-phase",nested.seen==8 && nested.x==5 && nested.observed==12 && trace==12 && initializerCalls==2);
        trace=0;initializerCalls=0;
        DirectValue direct=new DirectValue();
        row("direct-compound-before-later-plain",direct.seen==8 && direct.x==5 && trace==34 && initializerCalls==2);
        trace=0;initializerCalls=0;
        BareValue bare=new BareValue();
        row("bare-value-keeps-initializer-order",bare.seen==8 && bare.x==5 && trace==56 && initializerCalls==2);
    }
}
