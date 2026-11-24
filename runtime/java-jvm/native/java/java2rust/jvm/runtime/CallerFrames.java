package java2rust.jvm.runtime;
import java.lang.StackWalker;
import java.util.Set;
/** Runtime metadata only: no SOURCE algorithms or Java-supplied caller tuple. */
public final class CallerFrames {
 private static final StackWalker WALKER=StackWalker.getInstance(Set.of(
  StackWalker.Option.RETAIN_CLASS_REFERENCE,
  StackWalker.Option.SHOW_REFLECT_FRAMES,
  StackWalker.Option.SHOW_HIDDEN_FRAMES));
 private CallerFrames(){}
 public static Object[] capture(){
  var frames=WALKER.walk(stream->stream.limit(3).toList());
  if(frames.size()!=3)return new Object[0];
  Object[] result=new Object[12];
  for(int i=0;i<3;i++){
   var frame=frames.get(i);int at=i*4;
   result[at]=frame.getDeclaringClass();result[at+1]=frame.getMethodName();
   result[at+2]=frame.getDescriptor();result[at+3]=Integer.valueOf(frame.getByteCodeIndex());
  }
  return result;
 }
}
