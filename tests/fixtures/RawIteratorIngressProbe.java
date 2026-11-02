import java.util.ArrayList;
import java.util.List;
import java.util.Iterator;
public class RawIteratorIngressProbe {
    static class Cell { int value; Cell(int value){this.value=value;} }
    public static int run(){
        List raw=new ArrayList();
        Cell cell=new Cell(7);
        raw.add(cell);
        raw.add(null);
        Iterator<?> cursor=raw.iterator();
        Cell first=(Cell)cursor.next();
        if(first.value!=7)return 1;
        cell.value=9;
        if(first.value!=9)return 2;
        if(cursor.next()!=null||cursor.hasNext())return 3;
        return 0;
    }
    public static void main(String[] args){System.out.println(run());}
}
