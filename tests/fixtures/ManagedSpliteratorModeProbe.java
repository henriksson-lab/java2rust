import java.util.Spliterator;
import java.util.Objects;
import java.util.function.Consumer;
import java.util.stream.StreamSupport;
public class ManagedSpliteratorModeProbe {
    interface Base { int read(); void add(int value); }
    interface Provider extends Base { }
    static final class External implements Provider {
        int value; External(int value){this.value=value;}
        public int read(){return value;} public void add(int amount){value+=amount;}
    }
    static final class Cursor implements Spliterator<Provider> {
        long position; final long end; final Provider[] values; Consumer<? super Provider> saved; String trace="";
        Cursor(long start,long end,Provider[] values){position=start;this.end=end;this.values=values;}
        public boolean tryAdvance(Consumer<? super Provider> action){Objects.requireNonNull(action);trace+="A";saved=action;if(position==end)return false;Provider value=values[(int)position++];action.accept(value);return true;}
        public void forEachRemaining(Consumer<? super Provider> action){Objects.requireNonNull(action);trace+="B";saved=action;long index=position;position=end;while(index<end)action.accept(values[(int)index++]);}
        public Spliterator<Provider> trySplit(){long middle=(position+end)>>>1;if(middle==position)return null;Cursor child=new Cursor(position,middle,values);position=middle;return child;}
        public long estimateSize(){return end-position;} public int characteristics(){trace+="C";return ORDERED|SIZED|SUBSIZED;}
        public long getExactSizeIfKnown(){trace+="E";return end-position;}
    }
    static void check(boolean value){if(!value)throw new AssertionError();}
    public static void main(String[] args){
        External first=new External(3);Provider[] values={first,null,first,new External(9)};
        Cursor source=new Cursor(0,3,values);Spliterator<Provider> read=source;int[] total={0};
        Consumer<Object> ordinary=value->total[0]+=value==null?7:((Provider)value).read();
        read.tryAdvance(ordinary);check(source.saved==ordinary&&source.position==1&&total[0]==3);
        System.out.println("public="+source.position+":"+total[0]+":"+(source.saved==ordinary));
        Consumer<Provider> typed=value->total[0]+=value==null?7:value.read();read.forEachRemaining(typed);
        check(source.position==3&&total[0]==13&&source.saved==typed);
        try{read.tryAdvance(null);throw new AssertionError();}catch(NullPointerException expected){check(source.saved==typed&&source.position==3);}
        System.out.println("owned="+source.position+":"+total[0]+":"+(source.saved==typed));
        Cursor splitting=new Cursor(0,4,values);Spliterator<Provider> prefix=splitting.trySplit();check(prefix!=splitting&&prefix.estimateSize()==2&&splitting.estimateSize()==2);
        System.out.println("split="+splitting.estimateSize()+":"+prefix.estimateSize()+":"+(prefix!=splitting));
        Cursor bulk=new Cursor(0,4,values);try{bulk.forEachRemaining(value->{throw new IllegalArgumentException("boom");});}catch(IllegalArgumentException expected){check(bulk.position==4&&expected.getMessage().equals("boom"));}
        Cursor advance=new Cursor(0,4,values);try{advance.tryAdvance(value->{throw new IllegalArgumentException("boom");});}catch(IllegalArgumentException expected){check(advance.position==1);}
        System.out.println("failure="+bulk.position+":"+advance.position);
        Cursor retained=new Cursor(0,3,values);int[] a={0},b={0};Consumer<Object> one=value->a[0]+=value==null?7:((Provider)value).read();Consumer<Object> two=value->b[0]+=value==null?7:((Provider)value).read();
        retained.tryAdvance(one);Consumer<? super Provider> old=retained.saved;retained.tryAdvance(two);old.accept(first);
        check(a[0]==6&&b[0]==7&&old==one&&retained.saved==two);
        System.out.println("replay="+a[0]+":"+b[0]+":"+(old==one)+":"+(retained.saved==two));
        Cursor sized=new Cursor(0,3,values);int[] maps={0};long count=StreamSupport.stream(sized,false).map(value->{maps[0]++;return value;}).count();
        check(count==3&&maps[0]==0&&sized.position==0&&sized.trace.equals("CE"));
        System.out.println("count="+count+":"+maps[0]+":"+sized.position+":"+sized.trace);
        try{source.getComparator();throw new AssertionError();}catch(IllegalStateException expected){check(expected.getMessage()==null);System.out.println("comparator=null");}
    }
}
