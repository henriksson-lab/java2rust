package directarray;
class Cell<A> {
    int x;
    int get() { return x; }
}
public class DirectClassArrayProbe {
    public static int run() {
        Cell<String> c=new Cell<String>();
        c.x=7;
        Cell<?>[] a=new Cell<?>[1];
        if(a.length!=1 || a[0]!=null)return 1;
        a[0]=c;
        c.x=9;
        if(a[0]!=c)return 2;
        if(a[0].get()!=9)return 3;
        Cell<?> saved=a[0];
        a[0]=null;
        if(a[0]!=null || saved!=c || saved.get()!=9)return 4;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
