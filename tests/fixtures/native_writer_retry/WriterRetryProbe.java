import java.io.FileOutputStream;
import java.io.OutputStreamWriter;
import java.io.IOException;
public class WriterRetryProbe {
 public static int run() throws IOException {
  FileOutputStream stream=new FileOutputStream("native-writer-retry.bin");
  OutputStreamWriter writer=new OutputStreamWriter(stream);
  writer.write("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"); stream.close();
  int failures=0;
  try{writer.flush();failures|=1;}catch(IOException expected){}
  try{writer.write("BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB");}catch(IOException unexpected){failures|=2;}
  try{writer.write("C");failures|=4;}catch(IOException expected){}
  try{writer.close();}catch(IOException unexpected){failures|=8;}
  try{writer.write("D");failures|=16;}catch(IOException expected){}
  writer.close();return failures;
 }
 public static void main(String[] args)throws IOException{System.out.println(run());}
}
