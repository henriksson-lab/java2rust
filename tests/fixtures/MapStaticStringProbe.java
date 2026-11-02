import java.util.Map;
import java.util.HashMap;
import java.util.Collection;
public class MapStaticStringProbe {
 static Map<String,Object> map=new HashMap<>();
 public static int run(){
  String text=new String("same");map.put("v",text);Collection<Object> values=map.values();
  Object value=values.iterator().next();if(value!=text)return 1;
  String read=(String)value;if(!read.equals("same"))return 2;
  map.put("v",null);if(values.iterator().next()!=null)return 3;
  return 0;
 }
 public static void main(String[] args){System.out.println(run());}
}
