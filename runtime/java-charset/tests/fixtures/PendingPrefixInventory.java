import java.nio.*;
import java.nio.charset.*;
public final class PendingPrefixInventory {
 static final char[] H="0123456789abcdef".toCharArray();
 static String hex(ByteBuffer b){StringBuilder x=new StringBuilder();for(int i=0;i<b.position();i++){int a=b.get(i)&255;x.append(H[a>>>4]).append(H[a&15]);}return x.toString();}
 public static void main(String[]args)throws Exception{
  if(!System.getProperty("java.version").equals("19.0.2"))throw new AssertionError("JDK19.0.2 required");int profiles=0,total=0;
  System.out.println("charset\tunit\tfirst_result\tend_bytes\tend_result\tflush_bytes\tflush_result");
  for(Charset cs:Charset.availableCharsets().values()){
   if(!cs.canEncode())continue;profiles++;CharsetEncoder e=cs.newEncoder().onMalformedInput(CodingErrorAction.REPLACE).onUnmappableCharacter(CodingErrorAction.REPLACE);CharBuffer in=CharBuffer.allocate(1);ByteBuffer out=ByteBuffer.allocate(16);int count=0;
   for(int unit=0;unit<=65535;unit++){
    if(Character.isSurrogate((char)unit))continue;e.reset();in.clear();in.put((char)unit).flip();out.clear();CoderResult first=e.encode(in,out,false);
    if(first.isError()||first.isOverflow())throw new AssertionError("Noncomplete unit with16output: "+cs+"/"+unit+"/"+first);
    if(in.position()==1&&out.position()==0){
     out.clear();CoderResult end=e.encode(CharBuffer.allocate(0),out,true);String ended=hex(out);if(!end.isUnderflow())throw new AssertionError("End:"+end);out.clear();CoderResult flush=e.flush(out);if(!flush.isUnderflow())throw new AssertionError("Flush:"+flush);
     System.out.println(cs.name()+"\t"+Integer.toHexString(unit)+"\t"+first+"\t"+ended+"\t"+end+"\t"+hex(out)+"\t"+flush);count++;total++;
    }
   }
   System.err.println("PROFILE\t"+cs.name()+"\t"+count);
  }
  System.err.println("PASS\tprofiles="+profiles+"\tnonSurrogateConsumedWithoutOutput="+total);
 }
}
