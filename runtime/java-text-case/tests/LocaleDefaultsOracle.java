import java.io.*;
import java.util.*;

public class LocaleDefaultsOracle {
    static String units(String text) {
        StringJoiner out=new StringJoiner(",");for(int i=0;i<text.length();i++)out.add(Integer.toHexString(text.charAt(i)));return out.toString();
    }
    public static void main(String[] args)throws Exception {
        if(!System.getProperty("java.version").equals("19.0.2"))throw new AssertionError("pinned JDK required");
        Locale[] headers={Locale.US,new Locale("tr"),Locale.GERMAN,new Locale("lt"),Locale.ROOT,new Locale("en","US"),new Locale("th","TH"),null};
        ArrayList<Locale> escaped=new ArrayList<>();
        BufferedReader input=new BufferedReader(new InputStreamReader(System.in));String line;
        String sample="IΣAภาษาไทยΣ";
        while((line=input.readLine())!=null) {
            String[] parts=line.split(" ");String status="ok";Locale value;
            try {
                switch(parts[0]) {
                    case "G": value=Locale.getDefault();break;
                    case "D": value=Locale.getDefault(Locale.Category.DISPLAY);break;
                    case "F": value=Locale.getDefault(Locale.Category.FORMAT);break;
                    case "S": Locale.setDefault(headers[Integer.parseInt(parts[1])]);value=Locale.getDefault();break;
                    case "T":
                        Locale.Category category=parts[1].equals("N")?null:parts[1].equals("D")?Locale.Category.DISPLAY:Locale.Category.FORMAT;
                        Locale.setDefault(category,headers[Integer.parseInt(parts[2])]);value=Locale.getDefault();break;
                    case "R": value=Locale.getDefault();escaped.add(value);break;
                    case "E": value=escaped.get(Integer.parseInt(parts[1]));break;
                    default: throw new AssertionError("unknown request");
                }
            }catch(NullPointerException e){status="java.lang.NullPointerException:"+units(e.getMessage());value=Locale.getDefault();}
            StringBuilder identities=new StringBuilder();for(Locale header:headers)identities.append(value==header?'1':'0');
            System.out.println(status+"|"+identities+"|"+units(value.toString())+"|"+value.hashCode()+"|"+units(sample.toLowerCase(value))+"|"+units(sample.toLowerCase()));
        }
    }
}
