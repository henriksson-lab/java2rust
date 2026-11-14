public class ImplicitFieldThrowProbe {
    static class Parent {
        static int calls;
        int value=fail();
        static int fail(){calls++;throw new IllegalStateException("field-phase");}
    }
    static class Child extends Parent {}
    public static int run(){
        try {new Child();return 4;}
        catch(IllegalStateException caught){return Parent.calls==1?0:5;}
    }
    public static void main(String[] args){System.out.println(run());}
}
