import java.util.ArrayList;
import java.util.List;
import java.util.Iterator;
import java.util.ListIterator;
import java.util.Map;
import java.util.HashMap;
public class ListCursorRoutesProbe {
 static class Cell { int value; Cell(int value){this.value=value;} }
 static class Holder {
  Iterator<?> cursor;
  Holder(Iterator<?> cursor){this.cursor=cursor;}
  Iterator<?> take(){return cursor;}
 }
 static Iterator<?> make(List raw){return raw.iterator();}
 public static int run(){
  List raw=new ArrayList();Cell cell=new Cell(7);raw.add(cell);raw.add(null);
  Holder holder=new Holder(make(raw));
  Iterator<?> escaped=holder.take();Cell read=(Cell)escaped.next();
  cell.value=9;if(read.value!=9)return 1;
  if(escaped.next()!=null||escaped.hasNext())return 2;
  ListIterator<Object> edit=raw.listIterator();
  if(((Cell)edit.next()).value!=9)return 3;
  edit.set(null);if(raw.get(0)!=null)return 4;
  edit.add(cell);if(((Cell)edit.previous()).value!=9)return 5;
  edit.remove();if(raw.size()!=2||raw.get(0)!=null)return 6;
  return 0;
 }
 public static void main(String[] args){System.out.println(run());}
}
