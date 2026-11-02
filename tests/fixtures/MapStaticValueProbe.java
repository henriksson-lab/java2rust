import java.util.Map;
import java.util.HashMap;
import java.util.Collection;
import java.util.Iterator;
public class MapStaticValueProbe {
 static class Cell { int value; Cell(int value){this.value=value;} }
 static Map<String,Object> map=new HashMap<>();
 public static int run(){
  Cell cell=new Cell(4);map.put("v",cell);
  Collection<Object> values=map.values();Iterator<Object> cursor=values.iterator();
  Cell first=(Cell)cursor.next();cell.value=7;if(first.value!=7||cursor.hasNext())return 1;
  map.put("v",null);if(values.iterator().next()!=null)return 2;
  map.put("v",cell);Cell second=(Cell)values.iterator().next();if(first!=second)return 3;
  map.put("v",new Cell(11));Cell last=(Cell)values.iterator().next();
  if(last.value!=11||first.value!=7)return 4;
  return 0;
 }
 public static void main(String[] args){System.out.println(run());}
}
