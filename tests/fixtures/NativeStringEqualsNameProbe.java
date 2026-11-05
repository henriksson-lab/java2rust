public class NativeStringEqualsNameProbe {
    static boolean same(java.lang.String left,java.lang.String __java_equals_receiver){return left.equals(__java_equals_receiver);}
    public static void main(java.lang.String[] args){
        java.lang.String left=new java.lang.String("left");
        java.lang.String other=new java.lang.String("other");
        boolean different=same(left,other);
        boolean alias=same(left,left);
        System.out.println("different:"+different);
        System.out.println("alias:"+alias);
        if(different || !alias)throw new AssertionError("reference argument name");
    }
}
