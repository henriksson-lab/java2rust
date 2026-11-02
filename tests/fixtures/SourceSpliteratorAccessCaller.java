import java.util.Spliterator;
import java.util.function.IntConsumer;
public class SourceSpliteratorAccessCaller {
    static void check(boolean value) { if (!value) throw new AssertionError(); }
    public static void main(String[] args) {
        SourceIntCursor source = new SourceIntCursor(0,8);
        Spliterator.OfInt view=source, alias=view;
        check(view==source && alias==view);
        check(view.estimateSize()==8 && view.getExactSizeIfKnown()==8);
        check(view.hasCharacteristics(0x4040));
        try { view.getComparator(); throw new AssertionError(); } catch (IllegalStateException expected) {}
        int[] sum={0}; boolean[] first={true};
        check(view.tryAdvance((int value)->{
            sum[0]+=value;
            if(first[0]) {
                first[0]=false;
                check(alias.estimateSize()==7);
                check(alias.tryAdvance((int next)->sum[0]+=next));
            }
        }));
        check(sum[0]==14 && alias.estimateSize()==6);
        Spliterator.OfInt child=alias.trySplit();
        check(child!=null && child!=view && child.estimateSize()==3 && view.estimateSize()==3);
        int[] draws={0};child.forEachRemaining((int value)->{check(value==7);draws[0]++;});
        check(draws[0]==3 && child.estimateSize()==0 && child.trySplit()==null);
        try {child.tryAdvance((IntConsumer)null);throw new AssertionError();}catch(NullPointerException expected){}
        Spliterator.OfInt failed=new SourceIntCursor(0,3);
        try {failed.tryAdvance((int value)->{throw new IllegalStateException("advance");});throw new AssertionError();}catch(IllegalStateException expected){}
        check(failed.estimateSize()==2);
        try {failed.forEachRemaining((int value)->{throw new IllegalArgumentException("bulk");});throw new AssertionError();}catch(IllegalArgumentException expected){}
        check(failed.estimateSize()==0);
        System.out.println("source-int-access=ok");
    }
}
