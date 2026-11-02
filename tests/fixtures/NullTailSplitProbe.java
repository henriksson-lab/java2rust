import java.util.regex.Pattern;
public final class NullTailSplitProbe {
 static final class NullText implements CharSequence {
  final String text;NullText(String text){this.text=text;}
  public int length(){return text.length();}
  public char charAt(int i){return text.charAt(i);}
  public CharSequence subSequence(int a,int b){return new NullText(text.substring(a,b));}
  public String toString(){return null;}
 }
 static final class MixedText implements CharSequence {
  final String text;MixedText(String text){this.text=text;}
  public int length(){return text.length();}
  public char charAt(int i){return text.charAt(i);}
  public CharSequence subSequence(int a,int b){return new MixedText(text.substring(a,b));}
  public String toString(){return text.equals("a")?null:text;}
 }
 public static int run(){
  Pattern pattern=Pattern.compile(",");
  String[] inputs={"ab","a,b,",",ab"};int[] limits={-1,0,1,2};int cases=0,throwsSeen=0;
  for(int i=0;i<inputs.length;i++)for(int k=0;k<limits.length;k++){
   int limit=limits[k];String[] result=null;boolean threw=false;
   try{result=pattern.split(new NullText(inputs[i]),limit);}catch(NullPointerException expected){threw=true;}
   cases++;
   if(i!=0&&limit==0){if(!threw)return 1;throwsSeen++;}
   else{
    if(threw)return 2;
    int expected=i==0||limit==1?1:limit==2?2:i==1?3:2;
    if(result.length!=expected)return 3;
    for(int j=0;j<result.length;j++)if(result[j]!=null)return 4;
   }
  }
  if(cases!=12||throwsSeen!=2)return 5;
  String[] mixed=pattern.split(new MixedText("a,b,"),0);
  if(mixed.length!=2||mixed[0]!=null||!mixed[1].equals("b"))return 6;
  mixed=pattern.split(new MixedText("a,b"),0);
  if(mixed.length!=2||mixed[0]!=null||!mixed[1].equals("b"))return 7;
  return 0;
 }
 public static void main(String[] args){System.out.println(run());}
}
