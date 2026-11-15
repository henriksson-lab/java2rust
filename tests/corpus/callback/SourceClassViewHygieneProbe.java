package classhygiene;
class __JavaWildcardClassViewCellOps {}
class __JavaWildcardClassViewCellHeader {}
class Cell<T> {
    int value;
    Cell(int value) { this.value=value; }
    public int get() { return value; }
    public int fromHeader() { return 11; }
    public int originalIdentity() { return 12; }
    public int __java_class_view_from_header() { return 13; }
    public int __java_class_view_identity() { return 14; }
}
public class SourceClassViewHygieneProbe {
    public static int run() {
        Cell<String> typed=new Cell<String>(7);
        Cell<?> view=typed;
        Cell<?> again=typed;
        if(view!=typed || view!=again)return 1;
        if(view.get()!=7 || view.fromHeader()!=11 || view.originalIdentity()!=12)return 2;
        if(view.__java_class_view_from_header()!=13 || view.__java_class_view_identity()!=14)return 3;
        typed.value=8;
        if(again.get()!=8)return 4;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
