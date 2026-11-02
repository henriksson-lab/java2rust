import java.util.ArrayList;
import java.util.List;
import java.util.Iterator;
public class RawCursorCastsProbe {
 static class Cell { int value; Cell(int value){this.value=value;} }
 public static int run(){
  List raw=new ArrayList();Cell cell=new Cell(4);raw.add(null);raw.add("wrong");raw.add(cell);
  Iterator<?> cursor=raw.iterator();Cell empty=(Cell)cursor.next();if(empty!=null)return 1;
  int caught=0;try{Cell wrong=(Cell)cursor.next();return 2;}catch(ClassCastException expected){caught++;}
  Cell read=(Cell)cursor.next();cell.value=6;if(read.value!=6||caught!=1||cursor.hasNext())return 3;
  return 0;
 }
 public static void main(String[] args){System.out.println(run());}
}
