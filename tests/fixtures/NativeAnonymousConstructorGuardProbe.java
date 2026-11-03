import java.util.*;
public class NativeAnonymousConstructorGuardProbe {
 static final List<String> values=new ArrayList<String>(){@Override public boolean isEmpty(){return false;}};
 static final Map<String,String> mapping=new HashMap<String,String>(){@Override public boolean isEmpty(){return false;}};
 static final Map.Entry<String,String> entry=new AbstractMap.SimpleEntry<String,String>("key","value"){@Override public String getKey(){return "override";}};
 static int run(){return !values.isEmpty()&&!mapping.isEmpty()&&entry.getKey().equals("override")?0:1;}
 public static void main(String[] args){System.out.println(run());}
}
