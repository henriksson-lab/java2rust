import java.io.ByteArrayOutputStream;
import java.io.OutputStreamWriter;
import java.io.IOException;
public class WriterGrowthProbe {
 public static int run() throws IOException {
  ByteArrayOutputStream bytes=new ByteArrayOutputStream();
  OutputStreamWriter writer=new OutputStreamWriter(bytes);
  writer.write("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"); if(bytes.size()!=0)return 1;
  writer.write("BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB"); if(bytes.size()!=100)return 2;
  writer.close();return bytes.size()==300?0:3;
 }
 public static void main(String[] args)throws IOException{System.out.println(run());}
}
