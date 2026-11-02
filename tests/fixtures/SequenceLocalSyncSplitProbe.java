import java.util.regex.Pattern;
import java.util.function.Supplier;
public final class SequenceLocalSyncSplitProbe {
 static String[] output;
 static final class Sequence implements CharSequence {
  final Supplier<String> local=()->"local";
  public int length(){return 3;}
  public char charAt(int i){return "a|b".charAt(i);}
  public CharSequence subSequence(int a,int b){return "a|b".subSequence(a,b);}
  public String toString(){return "a|b";}
 }
 public static int run(){
  Sequence value=new Sequence();
  output=Pattern.compile("\\|").split(value,0);
  if(output.length!=2||!output[0].equals("a")||!output[1].equals("b"))return 1;
  if(!value.local.get().equals("local"))return 2;
  String[] alias=output;alias[0]="shared";if(!output[0].equals("shared"))return 3;
  return 0;
 }
 public static void main(String[] args){System.out.println(run());}
}
