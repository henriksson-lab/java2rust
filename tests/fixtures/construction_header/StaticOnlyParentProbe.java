public class StaticOnlyParentProbe {
    static int hits;
    static class Parent { static { hits++; } }
    static class Child extends Parent {}
    public static int run(){
        new Child();
        if(hits!=1)return 1;
        new Child();
        return hits==1?0:2;
    }
    public static void main(String[] args){System.out.println(run());}
}
