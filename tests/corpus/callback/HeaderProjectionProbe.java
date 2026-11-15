import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
public class HeaderProjectionProbe {
    static int collect(String[] headers) {
        Map<String,Integer> map=new LinkedHashMap<>();
        List<String> names=null;
        for(int i=0;i<headers.length;i++) {
            final String header=headers[i];
            final boolean blank=header==null || header.isEmpty();
            final boolean duplicate=blank ? false : map.containsKey(header);
            if(duplicate)throw new IllegalArgumentException();
            if(header!=null) {
                map.put(header,Integer.valueOf(i));
                if(names==null)names=new ArrayList<>(headers.length);
                names.add(header);
            }
        }
        return map.size();
    }
    public static void main(String[] args) {
        if(collect(new String[]{"a",null,"b"})!=2)throw new AssertionError();
        System.out.println(0);
    }
}
