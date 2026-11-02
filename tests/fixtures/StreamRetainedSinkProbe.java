import java.util.*;import java.util.function.*;import java.util.stream.*;
public class StreamRetainedSinkProbe {
 static class Keeper implements Spliterator<Integer>{Consumer<? super Integer> saved;boolean used;
 public boolean tryAdvance(Consumer<? super Integer>a){saved=a;if(used)return false;used=true;a.accept(1);return true;}
 public void forEachRemaining(Consumer<? super Integer>a){saved=a;if(!used){used=true;a.accept(1);}}
 public Spliterator<Integer>trySplit(){return null;}public long estimateSize(){return Long.MAX_VALUE;}public int characteristics(){return 0;}}
 public static void main(String[]args){Keeper k=new Keeper();List<Integer>values=StreamSupport.stream(k,false).collect(Collectors.toList());System.out.println("before="+values);k.saved.accept(2);System.out.println("after="+values);Keeper m=new Keeper();List<Integer>mapped=StreamSupport.stream(m,false).map(x->x+10).collect(Collectors.toList());m.saved.accept(2);System.out.println("mapped="+mapped);Keeper f=new Keeper();int[]sum={0};StreamSupport.stream(f,false).forEach(x->sum[0]+=x);f.saved.accept(2);System.out.println("sum="+sum[0]);}
}
