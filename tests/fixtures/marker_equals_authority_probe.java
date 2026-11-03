import ext.Marker;
public class MarkerEqualsAuthorityProbe {
    static class Cell implements Marker {
        int calls;
        public boolean equals(Object other) {calls++;return true;}
    }
    static java.lang.Object expose(Cell value) {return value;}
    public static void main(String[] args) {
        Cell a=new Cell(),b=new Cell();java.lang.Object erased=expose(a);
        if(erased.equals(b))throw new AssertionError("must inherit Object identity");
        if(!erased.equals(a))throw new AssertionError("same object");
        if(a.calls!=0)throw new AssertionError("not an override");
    }
}
