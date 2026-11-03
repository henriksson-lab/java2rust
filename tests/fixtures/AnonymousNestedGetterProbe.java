public class AnonymousNestedGetterProbe {
    public static void main(String[] args){
        Object firstValue=LeftOwner.Box.make(),secondValue=RightOwner.Box.make();
        if(!firstValue.equals(null)||!secondValue.equals(null)||LeftOwner.Box.count()!=1||RightOwner.Box.count()!=1)throw new AssertionError(1);
        if(!firstValue.getClass().getName().equals("LeftOwner$Box$1")||!secondValue.getClass().getName().equals("RightOwner$Box$1"))throw new AssertionError(2);
        if(firstValue.getClass()==secondValue.getClass()||!firstValue.getClass().getSimpleName().equals(""))throw new AssertionError(3);
        System.out.println("0");
    }
}
class LeftOwner { static class Box {
    static int calls; static int count(){return calls;}
    static Object make(){return new Object(){public boolean equals(Object other){calls++;return other==null;}};}
}}
class RightOwner { static class Box {
    static int calls; static int count(){return calls;}
    static Object make(){return new Object(){public boolean equals(Object other){calls++;return other==null;}};}
}}
