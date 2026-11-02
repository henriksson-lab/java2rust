import java.util.*;
import java.util.function.*;
import java.util.stream.*;
public class StreamFactoryLifecycleProbe {
 static StringBuilder trace=new StringBuilder();
 static final class Cursor implements Spliterator<Integer> {
  int position; final int end; final int flags; Cursor(int end,int flags){this.end=end;this.flags=flags;}
  public boolean tryAdvance(Consumer<? super Integer> a){trace.append("A");Objects.requireNonNull(a);if(position==end)return false;a.accept(position++);return true;}
  public void forEachRemaining(Consumer<? super Integer>a){trace.append("B");Objects.requireNonNull(a);int start=position;position=end;for(int i=start;i<end;i++)a.accept(i);}
  public Spliterator<Integer> trySplit(){trace.append("S");return null;}
  public long estimateSize(){trace.append("E");return end-position;}
  public int characteristics(){trace.append("C");return flags;}
  public Comparator<? super Integer> getComparator(){trace.append("G");if((flags&SORTED)==0)throw new IllegalStateException();return null;}
 }
 static void row(String label,Object result){System.out.println(label+"="+result+":"+trace);trace.setLength(0);}
 public static void main(String[]args){
  Cursor c=new Cursor(4,Spliterator.SIZED|Spliterator.SUBSIZED);Stream<Integer>s=StreamSupport.stream(c,false);row("factory",c.position);c.position=1;row("count-alias",s.map(x->{trace.append("M");return x;}).count());
  c=new Cursor(4,Spliterator.SIZED);s=StreamSupport.stream(c,false);trace.setLength(0);row("filter-count",s.filter(x->{trace.append("F");return x%2==0;}).count());
  c=new Cursor(4,Spliterator.SIZED);s=StreamSupport.stream(c,false);trace.setLength(0);s.map(x->{trace.append("M");return x;}).forEach(x->trace.append("X"));row("map-bulk",c.position);
  c=new Cursor(4,Spliterator.SIZED);s=StreamSupport.stream(c,false);trace.setLength(0);s.limit(2).forEach(x->trace.append("X"));row("limit",c.position);
  c=new Cursor(4,Spliterator.SIZED);s=StreamSupport.stream(c,false);trace.setLength(0);row("short",s.anyMatch(x->{trace.append("P");return true;}));row("short-position",c.position);
  c=new Cursor(4,Spliterator.SORTED|Spliterator.ORDERED);s=StreamSupport.stream(c,false);row("sorted-factory",c.position);s.close();
  c=new Cursor(4,Spliterator.SIZED);s=StreamSupport.stream(c,false);trace.setLength(0);try{s.forEach(x->{trace.append("X");throw new IllegalArgumentException();});}catch(IllegalArgumentException ok){}row("bulk-failure",c.position);
  c=new Cursor(4,Spliterator.SIZED);s=StreamSupport.stream(c,false);trace.setLength(0);try{s.limit(2).forEach(x->{trace.append("X");throw new IllegalArgumentException();});}catch(IllegalArgumentException ok){}row("advance-failure",c.position);
 }
}
