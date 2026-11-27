public class DeliveryOracle {
    public static void main(String[] args) {
        Object input=new Object(),other=new Object();
        System.out.println("before="+DeliveryState.boots);
        DeliveryProbe first=new DeliveryProbe(input);
        if(first.value!=7)throw new AssertionError("independent oracle initialization check");
        System.out.println("first="+DeliveryState.boots+":"+DeliveryState.marks+":"+first.value+":"+(first.ref==input)+":"+(first.kept==input));
        System.out.println("token="+first.token()+":"+(first.token()==DeliveryProbe.TOKEN));
        System.out.println("alias="+(first.alias(other)==input)+":"+(first.ref==other)+":"+(first.kept==input));
        System.out.println("change="+first.change(5));
        RuntimeException failure=new IllegalStateException("retained");
        try{first.fail(failure);throw new AssertionError();}catch(RuntimeException caught){System.out.println("throw="+(caught==failure)+":"+(first.ref==input)+":"+first.value);}
        System.out.println("null-alias="+(first.alias(null)==input)+":"+(first.ref==null));
        DeliveryProbe second=new DeliveryProbe(null);
        System.out.println("second="+DeliveryState.boots+":"+DeliveryState.marks+":"+second.value+":"+(second.ref==null)+":"+(second.kept==null)+":"+(second!=first));
        try{first.fail(null);throw new AssertionError();}catch(NullPointerException caught){System.out.println("throw-null="+caught.getClass().getName()+":"+(first.ref==input));}
    }
}
