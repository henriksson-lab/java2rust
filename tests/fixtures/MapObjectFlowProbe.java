import java.util.Map;
import java.util.HashMap;
import java.util.Collection;
public class MapObjectFlowProbe {
 static class Cell {int value; Cell(int value){this.value=value;}}
 static void putBoth(Map<String,Object> map,Object value){map.put("a",value);map.put("b",value);}
 public static int run(){
  Map<String,Object> map=new HashMap<>();Cell cell=new Cell(3);putBoth(map,cell);
  Collection<Object> values=map.values();cell.value=8;
  if(map.get("a")!=cell||map.get("b")!=cell)return 1;
  if(((Cell)values.iterator().next()).value!=8)return 2;
  putBoth(map,null);if(map.get("a")!=null||map.get("b")!=null)return 3;
  return 0;
 }
 public static void main(String[] args){System.out.println(run());}
}
