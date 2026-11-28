import java.io.BufferedReader;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;

/** Identity observations only. Does not intern strings or implement alias rules. */
public class UrlGetterIdentityOracle {
    static String[] fields(URL url) {
        return new String[]{url.getProtocol(),url.getAuthority(),url.getUserInfo(),url.getHost(),
            url.getPath(),url.getQuery(),url.getRef(),url.getFile()};
    }
    static void observe(String id,String spec) {
        try {
            URL first=new URL(spec), second=new URL(new String(spec.toCharArray()));
            String[] a=fields(first),b=fields(first);
            StringBuilder repeated=new StringBuilder(),shared=new StringBuilder(),empty=new StringBuilder();
            for (int i=0;i<a.length;i++) {
                repeated.append(a[i]==b[i]?'1':'0');empty.append(a[i]==""?'1':'0');
                for (int j=i+1;j<a.length;j++) if(a[i]!=null&&a[i]==a[j]) shared.append(i).append('=').append(j).append(',');
            }
            System.out.println(String.join("\t",id,"OK",repeated.toString(),shared.toString(),empty.toString(),
                Boolean.toString(first.getProtocol()==second.getProtocol()),
                Boolean.toString(first.toExternalForm()!=first.toExternalForm()),
                Boolean.toString(first.toExternalForm()==spec)));
        } catch (Throwable error) {System.out.println(id+"\tERROR");}
    }
    public static void main(String[] args)throws Exception {
        try(BufferedReader input=Files.newBufferedReader(Path.of(args[0]),StandardCharsets.US_ASCII)) {
            String line;
            while((line=input.readLine())!=null) {
                if(line.isEmpty()||line.startsWith("#"))continue;
                String[] row=line.split("\t",-1);
                if(row.length!=2)throw new IllegalArgumentException("invalid fixture row");
                observe(row[0],UrlParserOracle.decode(row[1]));
            }
        }
    }
}
