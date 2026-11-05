public class NativeStringEqualsOrderProbe {
    static class String {}
    static class Holder { java.lang.String value; Holder(java.lang.String value){this.value=value;} }
    static Holder holder;
    static int trace, receiverCalls, argumentCalls;
    static Holder receiver(){receiverCalls++;trace=trace*10+1;return holder;}
    static java.lang.String argument(boolean fail,boolean rebind){
        argumentCalls++;trace=trace*10+2;
        if(rebind)holder.value=new java.lang.String("changed");
        if(fail)throw new IllegalStateException("argument");
        return new java.lang.String("old");
    }
    static void reset(java.lang.String value){holder=new Holder(value);trace=0;receiverCalls=0;argumentCalls=0;}
    static void row(java.lang.String name,boolean pass){System.out.println(name+":"+pass);if(!pass)throw new AssertionError(name);}
    public static void main(java.lang.String[] args){
        reset(null);
        boolean npe=false;
        try{receiver().value.equals(argument(false,false));}catch(NullPointerException expected){npe=true;}
        row("argument-before-null-receiver",npe && trace==12 && receiverCalls==1 && argumentCalls==1);
        reset(null);
        boolean argumentWon=false;
        try{receiver().value.equals(argument(true,false));}catch(IllegalStateException expected){argumentWon=true;}
        row("argument-throw-wins",argumentWon && trace==12 && receiverCalls==1 && argumentCalls==1);
        reset(new java.lang.String("old"));
        java.lang.String original=holder.value;
        boolean equal=receiver().value.equals(argument(false,true));
        row("receiver-header-before-reentry",equal && original!=holder.value && original.equals("old") && holder.value.equals("changed") && trace==12 && receiverCalls==1 && argumentCalls==1);
        java.lang.String units=new java.lang.String("\uD800");
        row("null-object-and-utf16-content",!units.equals(null) && !units.equals(Integer.valueOf(7)) && units.equals(new java.lang.String("\uD800")) && !units.equals(new java.lang.String("\uD801")));
    }
}
