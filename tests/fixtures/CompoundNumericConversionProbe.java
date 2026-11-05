public class CompoundNumericConversionProbe {
    static class Cell { byte small; int whole; Cell(byte small,int whole){this.small=small;this.whole=whole;} }
    static Cell current;
    static int receiverCalls, rhsCalls, bytePicks, doublePicks;
    static Cell owner(){receiverCalls++;return current;}
    static double fractional(){rhsCalls++;return 1.5;}
    static double zero(){rhsCalls++;return 0.0;}
    static String pick(byte value){bytePicks++;return "byte:"+value;}
    static String pick(double value){doublePicks++;return "double:"+value;}
    static void reset(byte small,int whole){current=new Cell(small,whole);receiverCalls=0;rhsCalls=0;bytePicks=0;doublePicks=0;}
    static void row(String name,boolean pass){System.out.println(name+":"+pass);if(!pass)throw new AssertionError(name);}
    public static void main(String[] args){
        reset((byte)10,0);
        String chosen=pick(owner().small+=fractional());
        row("field-value-static-byte",chosen.equals("byte:11") && current.small==11 && bytePicks==1 && doublePicks==0 && receiverCalls==1 && rhsCalls==1);
        reset((byte)127,0);
        byte converted=(owner().small+=fractional());
        row("field-narrowed-store",converted==-128 && current.small==converted && receiverCalls==1 && rhsCalls==1);
        reset((byte)0,8);
        int positive=(owner().whole/=zero());
        boolean positiveStored=positive==Integer.MAX_VALUE && current.whole==positive;
        current.whole=-8;
        int negative=(owner().whole/=zero());
        boolean negativeStored=negative==Integer.MIN_VALUE && current.whole==negative;
        current.whole=0;
        int nan=(owner().whole/=zero());
        row("floating-zero-int-conversion",positiveStored && negativeStored && nan==0 && current.whole==nan && receiverCalls==3 && rhsCalls==3);
    }
}
