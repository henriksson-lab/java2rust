package org.apache.commons.rng;

import java.util.Spliterator;
import java.util.function.Consumer;
import java.util.function.DoubleConsumer;
import java.util.function.IntConsumer;
import java.util.function.LongConsumer;
import java.util.function.ToIntFunction;
import java.util.stream.IntStream;
import java.util.stream.LongStream;
import java.util.stream.DoubleStream;

/** Scripted SOURCE inputs; all factories and cursors are pinned production. */
public final class ClientApiStreamOracle {
    static void check(boolean ok) { if (!ok) throw new AssertionError(); }
    static final class Port implements SplittableUniformRandomProvider {
        long value;
        int ints;
        int longs;
        int doubles;
        int ranged;
        int splits;
        double origin;
        double bound;
        UniformRandomProvider lastSource;
        Port child;
        IllegalStateException splitFailure;
        Port(long value) { this.value = value; }
        public int nextInt() { ints++; return (int) ++value; }
        public long nextLong() { longs++; return ++value; }
        public double nextDouble() { doubles++; return ++value / 16.0; }
        public int nextInt(int a, int b) { ranged++; origin=a; bound=b; value++; return a+1; }
        public long nextLong(long a, long b) { ranged++; origin=a; bound=b; value++; return a+1; }
        public double nextDouble(double a, double b) { ranged++; origin=a; bound=b; value++; return a+0.5; }
        public SplittableUniformRandomProvider split(UniformRandomProvider source) {
            if (source == null) throw new NullPointerException();
            splits++;
            lastSource=source;
            if (splitFailure != null) throw splitFailure;
            child=new Port(value+100);
            return child;
        }
    }

    // Only the genuinely abstract port is implemented: all scalar/ranged and
    // stream defaults below execute the original UniformRandomProvider code.
    static final class UniformPort implements UniformRandomProvider {
        long value;
        int draws;
        public long nextLong() { draws++; return value++; }
    }

    static final class DefaultSplitPort implements SplittableUniformRandomProvider {
        final long[] words;
        int cursor;
        int draws;
        int splits;
        DefaultSplitPort(long... words) { this.words = words; }
        public long nextLong() { draws++; return words[cursor++]; }
        public SplittableUniformRandomProvider split(UniformRandomProvider source) {
            splits++;
            return new DefaultSplitPort(source.nextLong());
        }
    }

    static void inheritedSplitSamplers() {
        DefaultSplitPort p = new DefaultSplitPort(Long.MIN_VALUE, -1L, 123L);
        SplittableUniformRandomProvider view = p;
        IntStream ints = view.ints(3, 10, 18);
        check(p.draws == 0 && p.cursor == 0 && p.splits == 0);
        int[] iv = ints.limit(2).toArray();
        check(iv.length == 2 && iv[0] == 14 && iv[1] == 17);
        check(p.draws == 2 && p.cursor == 2 && p.splits == 0);
        check(view.nextLong() == 123L && p.draws == 3 && p.cursor == 3);

        p = new DefaultSplitPort(8L, 14L, 123L);
        view = p;
        LongStream longs = view.longs(3, 10L, 18L);
        check(p.draws == 0 && p.cursor == 0 && p.splits == 0);
        long[] lv = longs.limit(2).toArray();
        check(lv.length == 2 && lv[0] == 14L && lv[1] == 17L);
        check(p.draws == 2 && p.cursor == 2 && p.splits == 0);
        check(view.nextLong() == 123L && p.draws == 3 && p.cursor == 3);

        p = new DefaultSplitPort(Long.MIN_VALUE, 0L, 123L);
        view = p;
        DoubleStream doubles = view.doubles(3, 2.0, 4.0);
        check(p.draws == 0 && p.cursor == 0 && p.splits == 0);
        double[] dv = doubles.limit(2).toArray();
        check(dv.length == 2 && dv[0] == 3.0 && dv[1] == 2.0);
        check(p.draws == 2 && p.cursor == 2 && p.splits == 0);
        check(view.nextLong() == 123L && p.draws == 3 && p.cursor == 3);
    }

    static void uniformFactories() {
        UniformPort p = new UniformPort();
        UniformRandomProvider alias = p;
        IntStream ints = alias.ints(2);
        check(p.draws == 0);
        check(alias.nextLong() == 0);
        int[] iv = ints.toArray();
        check(iv.length == 2 && iv[0] == 0 && iv[1] == 0 && p.draws == 3);
        p = new UniformPort();
        long[] lv = p.longs(2).toArray();
        check(lv.length == 2 && lv[0] == 0 && lv[1] == 1 && p.draws == 2);
        p = new UniformPort();
        double[] dv = p.doubles(2).toArray();
        check(dv.length == 2 && dv[0] == 0 && dv[1] == 0 && p.draws == 2);

        p = new UniformPort();
        check(p.ints().limit(2).toArray().length == 2 && p.draws == 2);
        p = new UniformPort();
        long[] ul = p.longs().limit(2).toArray();
        check(ul.length == 2 && ul[0] == 0 && ul[1] == 1 && p.draws == 2);
        p = new UniformPort();
        check(p.doubles().limit(2).toArray().length == 2 && p.draws == 2);

        // Width eight makes the original int/long sampler consume exactly
        // one draw; low scripted bits give an exactly representable double.
        p = new UniformPort();
        int[] ri = p.ints(2, 10, 18).toArray();
        check(ri.length == 2 && ri[0] == 10 && ri[1] == 10 && p.draws == 2);
        p = new UniformPort();
        long[] rl = p.longs(2, 10, 18).toArray();
        check(rl.length == 2 && rl[0] == 10 && rl[1] == 10 && p.draws == 2);
        p = new UniformPort();
        double[] rd = p.doubles(2, 2, 4).toArray();
        check(rd.length == 2 && rd[0] == 2 && rd[1] == 2 && p.draws == 2);
        p = new UniformPort();
        check(p.ints(10, 18).limit(2).toArray()[1] == 10 && p.draws == 2);
        p = new UniformPort();
        check(p.longs(10, 18).limit(2).toArray()[1] == 10 && p.draws == 2);
        p = new UniformPort();
        check(p.doubles(2, 4).limit(2).toArray()[1] == 2 && p.draws == 2);

        p = new UniformPort();
        boolean negative = false;
        try { p.ints(-1); } catch (IllegalArgumentException expected) { negative = true; }
        check(negative && p.draws == 0);
        boolean range = false;
        try { p.doubles(2, 2); } catch (IllegalArgumentException expected) { range = true; }
        check(range && p.draws == 0);
    }

    static void unboundedSplitFactories() {
        Port p = new Port(0);
        int[] i = p.ints().limit(2).toArray();
        check(i.length == 2 && i[0] == 1 && i[1] == 2 && p.ints == 2);
        p = new Port(0);
        long[] l = p.longs().limit(2).toArray();
        check(l.length == 2 && l[0] == 1 && l[1] == 2 && p.longs == 2);
        p = new Port(0);
        double[] d = p.doubles().limit(2).toArray();
        check(d.length == 2 && d[0] == 0.0625 && d[1] == 0.125 && p.doubles == 2);
        p = new Port(0);
        check(p.ints(10, 14).limit(2).toArray()[1] == 11 && p.ranged == 2);
        p = new Port(0);
        check(p.longs(100, 104).limit(2).toArray()[1] == 101 && p.ranged == 2);
        p = new Port(0);
        check(p.doubles(2, 4).limit(2).toArray()[1] == 2.5 && p.ranged == 2);
    }

    static void cursorMetadata() {
        Port p = new Port(0);
        int flags = Spliterator.SIZED | Spliterator.SUBSIZED | Spliterator.NONNULL | Spliterator.IMMUTABLE;
        Spliterator.OfInt ints = new UniformRandomProviderSupport.ProviderIntsSpliterator(0, 1, p, UniformRandomProvider::nextInt);
        Spliterator.OfLong longs = new UniformRandomProviderSupport.ProviderLongsSpliterator(0, 0, p, UniformRandomProvider::nextLong);
        Spliterator.OfDouble doubles = new UniformRandomProviderSupport.ProviderDoublesSpliterator(0, 0, p, UniformRandomProvider::nextDouble);
        Spliterator<SplittableUniformRandomProvider> refs = new UniformRandomProviderSupport.ProviderSplitsSpliterator(0, 0, p, p);
        check(ints.characteristics() == flags && longs.characteristics() == flags);
        check(doubles.characteristics() == flags && refs.characteristics() == flags);
        check(ints.estimateSize() == 1 && ints.trySplit() == null && p.splits == 0);
        check(ints.tryAdvance((int v) -> check(v == 1)) && ints.estimateSize() == 0);
        check(!ints.tryAdvance((int v) -> { throw new AssertionError(); }));
        check(ints.trySplit() == null && longs.trySplit() == null && doubles.trySplit() == null && refs.trySplit() == null);
        check(p.splits == 0 && p.ints == 1 && p.longs == 0 && p.doubles == 0);
    }

    static void factories() {
        Port p=new Port(0);
        SplittableUniformRandomProvider split=p;
        UniformRandomProvider alias=split;
        IntStream ints=split.ints(3);
        IntStream same=ints;
        check(p.ints==0 && p.longs==0 && p.splits==0);
        check(alias.nextLong()==1);
        int[] iv=ints.toArray();
        check(iv.length==3 && iv[0]==2 && iv[1]==3 && iv[2]==4 && p.ints==3 && p.splits==0);
        boolean consumed=false;
        try { same.toArray(); } catch (IllegalStateException expected) { consumed=true; }
        check(consumed && p.ints==3);

        p=new Port(0);
        LongStream longs=p.longs(3);
        check(p.longs==0 && p.splits==0);
        check(p.nextInt()==1);
        long[] lv=longs.toArray();
        check(lv.length==3 && lv[0]==2 && lv[1]==3 && lv[2]==4 && p.longs==3 && p.splits==0);

        p=new Port(0);
        DoubleStream doubles=p.doubles(3);
        check(p.doubles==0 && p.splits==0);
        check(p.nextLong()==1);
        double[] dv=doubles.toArray();
        check(dv.length==3 && dv[0]==0.125 && dv[1]==0.1875 && dv[2]==0.25 && p.doubles==3);

        p=new Port(0);
        IntStream ri=p.ints(4,10,14);
        check(p.ranged==0 && p.splits==0);
        p.nextLong();
        int[] riv=ri.limit(2).toArray();
        check(riv.length==2 && riv[0]==11 && riv[1]==11 && p.ranged==2 && p.origin==10 && p.bound==14 && p.value==3);
        p=new Port(0);
        LongStream rl=p.longs(4,100,104);
        check(p.ranged==0 && p.splits==0);
        p.nextLong();
        long[] rlv=rl.limit(2).toArray();
        check(rlv.length==2 && rlv[0]==101 && rlv[1]==101 && p.ranged==2 && p.origin==100 && p.bound==104 && p.value==3);
        p=new Port(0);
        DoubleStream rd=p.doubles(4,2,4);
        check(p.ranged==0 && p.splits==0);
        p.nextLong();
        double[] rdv=rd.limit(2).toArray();
        check(rdv.length==2 && rdv[0]==2.5 && rdv[1]==2.5 && p.ranged==2 && p.origin==2 && p.bound==4 && p.value==3);
        p=new Port(0);
        check(p.ints(0).toArray().length==0 && p.longs(0).toArray().length==0 && p.doubles(0).toArray().length==0);
        check(p.ints==0 && p.longs==0 && p.doubles==0 && p.splits==0);
    }

    static void nullEvenExhausted() {
        Port p=new Port(0);
        Spliterator.OfInt i=new UniformRandomProviderSupport.ProviderIntsSpliterator(0,0,p,UniformRandomProvider::nextInt);
        Spliterator.OfLong l=new UniformRandomProviderSupport.ProviderLongsSpliterator(0,0,p,UniformRandomProvider::nextLong);
        Spliterator.OfDouble d=new UniformRandomProviderSupport.ProviderDoublesSpliterator(0,0,p,UniformRandomProvider::nextDouble);
        Spliterator<SplittableUniformRandomProvider> refs=new UniformRandomProviderSupport.ProviderSplitsSpliterator(0,0,p,p);
        int caught=0;
        try { i.tryAdvance((IntConsumer)null); } catch (NullPointerException e) { check("action must not be null".equals(e.getMessage())); caught++; }
        try { l.tryAdvance((LongConsumer)null); } catch (NullPointerException e) { caught++; }
        try { d.tryAdvance((DoubleConsumer)null); } catch (NullPointerException e) { caught++; }
        try { i.forEachRemaining((IntConsumer)null); } catch (NullPointerException e) { caught++; }
        try { l.forEachRemaining((LongConsumer)null); } catch (NullPointerException e) { caught++; }
        try { d.forEachRemaining((DoubleConsumer)null); } catch (NullPointerException e) { caught++; }
        try { refs.tryAdvance((Consumer<SplittableUniformRandomProvider>)null); } catch (NullPointerException e) { caught++; }
        try { refs.forEachRemaining((Consumer<SplittableUniformRandomProvider>)null); } catch (NullPointerException e) { caught++; }
        check(caught==8 && p.value==0 && p.splits==0);
    }

    static void abruptCommitsAndReentry() {
        IllegalStateException sentinel=new IllegalStateException("cursor sentinel");
        Port p=new Port(0);
        int[] generatorCalls={0};
        Spliterator.OfInt i=new UniformRandomProviderSupport.ProviderIntsSpliterator(0,2,p,rng->{
            generatorCalls[0]++;
            if (generatorCalls[0]==1) throw sentinel;
            return rng.nextInt();
        });
        boolean caught=false;
        try { i.tryAdvance((int value)->{}); } catch (IllegalStateException e) { caught=e==sentinel; }
        check(caught && i.estimateSize()==1 && p.ints==0);
        int[] seen={0};
        check(i.tryAdvance((int value)->seen[0]=value));
        check(seen[0]==1 && generatorCalls[0]==2 && i.estimateSize()==0);

        Port longPort=new Port(0);
        Spliterator.OfLong l=new UniformRandomProviderSupport.ProviderLongsSpliterator(0,3,longPort,UniformRandomProvider::nextLong);
        caught=false;
        try { l.tryAdvance((long value)->{ throw sentinel; }); } catch (IllegalStateException e) { caught=e==sentinel; }
        check(caught && l.estimateSize()==2 && longPort.longs==1);
        long[] longSeen={0};
        check(l.tryAdvance((long value)->longSeen[0]=value));
        check(longSeen[0]==2 && longPort.longs==2 && l.estimateSize()==1);

        Port doublePort=new Port(0);
        Spliterator.OfDouble d=new UniformRandomProviderSupport.ProviderDoublesSpliterator(0,3,doublePort,UniformRandomProvider::nextDouble);
        int[] actions={0};
        caught=false;
        try { d.forEachRemaining((double value)->{ actions[0]++; throw sentinel; }); } catch (IllegalStateException e) { caught=e==sentinel; }
        check(caught && d.estimateSize()==0 && doublePort.doubles==1 && actions[0]==1);
        d.forEachRemaining((double value)->actions[0]++);
        check(doublePort.doubles==1 && actions[0]==1);
        int[] bulkGenerators={0};
        Spliterator.OfLong bulk=new UniformRandomProviderSupport.ProviderLongsSpliterator(0,3,p,rng->{ bulkGenerators[0]++; throw sentinel; });
        caught=false;
        try { bulk.forEachRemaining((long value)->actions[0]++); } catch (IllegalStateException e) { caught=e==sentinel; }
        check(caught && bulk.estimateSize()==0 && bulkGenerators[0]==1);
        bulk.forEachRemaining((long value)->actions[0]++);
        check(bulkGenerators[0]==1 && actions[0]==1);

        Port recursivePort=new Port(0);
        Spliterator.OfInt[] holder=new Spliterator.OfInt[1];
        holder[0]=new UniformRandomProviderSupport.ProviderIntsSpliterator(0,3,recursivePort,UniformRandomProvider::nextInt);
        int[] values={0,0};
        check(holder[0].tryAdvance((int value)->{
            values[0]=value;
            check(holder[0].estimateSize()==2);
            check(holder[0].tryAdvance((int nested)->{ values[1]=nested; check(holder[0].estimateSize()==1); }));
        }));
        check(values[0]==1 && values[1]==2 && recursivePort.ints==2 && holder[0].estimateSize()==1);
    }

    static void splitting() {
        Port p=new Port(0);
        int[] generated={0};
        ToIntFunction<SplittableUniformRandomProvider> gen=rng->{ generated[0]++; return rng.nextInt(); };
        Spliterator.OfInt parent=new UniformRandomProviderSupport.ProviderIntsSpliterator(0,6,p,gen);
        check(parent.tryAdvance((int value)->check(value==1)));
        Spliterator.OfInt child=parent.trySplit();
        check(child!=null && child!=parent && child.estimateSize()==2 && parent.estimateSize()==3 && p.splits==1 && p.lastSource==p);
        Port splitPort=p.child;
        check(child.tryAdvance((int value)->check(value==102)));
        check(parent.tryAdvance((int value)->check(value==2)));
        check(generated[0]==3 && splitPort.ints==1 && p.ints==2 && p.child==splitPort);

        IllegalStateException sentinel=new IllegalStateException("split sentinel");
        p=new Port(0);
        p.splitFailure=sentinel;
        parent=new UniformRandomProviderSupport.ProviderIntsSpliterator(0,8,p,UniformRandomProvider::nextInt);
        boolean caught=false;
        try { parent.trySplit(); } catch (IllegalStateException e) { caught=e==sentinel; }
        check(caught && parent.estimateSize()==4 && p.splits==1 && p.ints==0);
        p.splitFailure=null;
        child=parent.trySplit();
        check(child.estimateSize()==2 && parent.estimateSize()==2 && p.splits==2);

        p=new Port(0);
        Spliterator.OfLong huge=new UniformRandomProviderSupport.ProviderLongsSpliterator(5,Long.MAX_VALUE,p,UniformRandomProvider::nextLong);
        Spliterator.OfLong hugeChild=huge.trySplit();
        long half=(Long.MAX_VALUE-5)/2;
        check(hugeChild!=huge && hugeChild.estimateSize()==half && huge.estimateSize()==half && p.splits==1 && p.longs==0);

        Port source=new Port(10);
        Port rng=new Port(0);
        Spliterator<SplittableUniformRandomProvider> refs=new UniformRandomProviderSupport.ProviderSplitsSpliterator(0,4,source,rng);
        Spliterator<SplittableUniformRandomProvider> refsChild=refs.trySplit();
        check(refsChild!=refs && source.splits==1 && rng.splits==0 && refsChild.estimateSize()==2 && refs.estimateSize()==2);
        SplittableUniformRandomProvider[] accepted=new SplittableUniformRandomProvider[2];
        check(refsChild.tryAdvance(value->accepted[0]=value));
        check(rng.lastSource==source.child && accepted[0]==rng.child);
        check(refs.tryAdvance(value->accepted[1]=value));
        check(rng.lastSource==source && accepted[1]==rng.child && accepted[0]!=accepted[1] && rng.splits==2);
        check(source.value==10 && source.child.value==110);
    }


    // Test dispatch only: these helpers invoke factories and inspect errors.
    static String invalidInts(UniformRandomProvider p, int form) {
        try {
            if (form == 0) p.ints(-1);
            else if (form == 1) p.ints(3, 2);
            else if (form == 2) p.ints(0, 3, 2);
            else p.ints(-1, 3, 2);
        } catch (IllegalArgumentException e) { return e.getMessage(); }
        throw new AssertionError();
    }
    static String invalidLongs(UniformRandomProvider p, int form) {
        try {
            if (form == 0) p.longs(-1);
            else if (form == 1) p.longs(3, 2);
            else if (form == 2) p.longs(0, 3, 2);
            else p.longs(-1, 3, 2);
        } catch (IllegalArgumentException e) { return e.getMessage(); }
        throw new AssertionError();
    }
    static String invalidDoubles(UniformRandomProvider p, int form) {
        try {
            if (form == 0) p.doubles(-1);
            else if (form == 1) p.doubles(3, 2);
            else if (form == 2) p.doubles(0, 3, 2);
            else if (form == 3) p.doubles(-1, 3, 2);
            else if (form == 4) p.doubles(0, Double.NaN, 2);
            else p.doubles(0, 1, Double.POSITIVE_INFINITY);
        } catch (IllegalArgumentException e) { return e.getMessage(); }
        throw new AssertionError();
    }
    static void factoryValidation() {
        UniformPort uniform = new UniformPort();
        Port split = new Port(0);
        for (int kind = 0; kind < 2; kind++) {
            UniformRandomProvider p = kind == 0 ? uniform : split;
            check("Invalid stream size: -1".equals(invalidInts(p, 0)));
            check("Invalid stream size: -1".equals(invalidLongs(p, 0)));
            check("Invalid stream size: -1".equals(invalidDoubles(p, 0)));
            for (int form = 1; form <= 2; form++) {
                check("Invalid range: [3, 2)".equals(invalidInts(p, form)));
                check("Invalid range: [3, 2)".equals(invalidLongs(p, form)));
                check("Invalid range: [3.0, 2.0)".equals(invalidDoubles(p, form)));
            }
            // Invalid size wins over invalid range; zero size still validates range.
            check("Invalid stream size: -1".equals(invalidInts(p, 3)));
            check("Invalid stream size: -1".equals(invalidLongs(p, 3)));
            check("Invalid stream size: -1".equals(invalidDoubles(p, 3)));
            check("Invalid range: [NaN, 2.0)".equals(invalidDoubles(p, 4)));
            check("Invalid range: [1.0, Infinity)".equals(invalidDoubles(p, 5)));
        }
        check(uniform.draws == 0 && uniform.value == 0);
        check(split.ints == 0 && split.longs == 0 && split.doubles == 0 && split.ranged == 0 && split.splits == 0 && split.value == 0);
    }
    static void uniformZeroAndShortCircuit() {
        {
            UniformPort p = new UniformPort();
            check(p.ints(0).toArray().length == 0 && p.draws == 0);
            check(p.ints(0, 10, 18).toArray().length == 0 && p.draws == 0);
            check(p.ints().limit(0).toArray().length == 0 && p.draws == 0);
            check(p.ints(10, 18).limit(0).toArray().length == 0 && p.draws == 0);
            check(p.ints(4).limit(0).toArray().length == 0 && p.draws == 0);
            check(p.ints(4, 10, 18).limit(0).toArray().length == 0 && p.draws == 0);
            check(p.ints(4).limit(2).toArray().length == 2 && p.draws == 2);
            check(p.ints(4, 10, 18).limit(2).toArray().length == 2 && p.draws == 4);
        }
        {
            UniformPort p = new UniformPort();
            check(p.longs(0).toArray().length == 0 && p.draws == 0);
            check(p.longs(0, 10, 18).toArray().length == 0 && p.draws == 0);
            check(p.longs().limit(0).toArray().length == 0 && p.draws == 0);
            check(p.longs(10, 18).limit(0).toArray().length == 0 && p.draws == 0);
            check(p.longs(4).limit(0).toArray().length == 0 && p.draws == 0);
            check(p.longs(4, 10, 18).limit(0).toArray().length == 0 && p.draws == 0);
            check(p.longs(4).limit(2).toArray().length == 2 && p.draws == 2);
            check(p.longs(4, 10, 18).limit(2).toArray().length == 2 && p.draws == 4);
        }
        {
            UniformPort p = new UniformPort();
            check(p.doubles(0).toArray().length == 0 && p.draws == 0);
            check(p.doubles(0, 2, 4).toArray().length == 0 && p.draws == 0);
            check(p.doubles().limit(0).toArray().length == 0 && p.draws == 0);
            check(p.doubles(2, 4).limit(0).toArray().length == 0 && p.draws == 0);
            check(p.doubles(4).limit(0).toArray().length == 0 && p.draws == 0);
            check(p.doubles(4, 2, 4).limit(0).toArray().length == 0 && p.draws == 0);
            check(p.doubles(4).limit(2).toArray().length == 2 && p.draws == 2);
            check(p.doubles(4, 2, 4).limit(2).toArray().length == 2 && p.draws == 4);
        }
        UniformPort discarded = new UniformPort();
        discarded.ints(4, 10, 18);
        discarded.longs(4, 10, 18);
        discarded.doubles(4, 2, 4);
        check(discarded.draws == 0);
    }
    static void successfulBulkTraversal() {
        Port p = new Port(0);
        int[] iv = {0, 0, 0};
        int[] at = {0};
        Spliterator.OfInt i = new UniformRandomProviderSupport.ProviderIntsSpliterator(0, 3, p, UniformRandomProvider::nextInt);
        i.forEachRemaining((int v) -> { iv[at[0]] = v; at[0]++; });
        check(at[0] == 3 && iv[0] == 1 && iv[1] == 2 && iv[2] == 3 && p.ints == 3 && i.estimateSize() == 0);
        check(!i.tryAdvance((int v) -> { throw new AssertionError(); }));
        Port lp = new Port(0);
        long[] lv = {0, 0, 0}; at[0] = 0;
        Spliterator.OfLong l = new UniformRandomProviderSupport.ProviderLongsSpliterator(0, 3, lp, UniformRandomProvider::nextLong);
        l.forEachRemaining((long v) -> { lv[at[0]] = v; at[0]++; });
        check(at[0] == 3 && lv[0] == 1 && lv[1] == 2 && lv[2] == 3 && lp.longs == 3 && l.estimateSize() == 0);
        check(!l.tryAdvance((long v) -> { throw new AssertionError(); }));
        Port dp = new Port(0);
        double[] dv = {0, 0, 0}; at[0] = 0;
        Spliterator.OfDouble d = new UniformRandomProviderSupport.ProviderDoublesSpliterator(0, 3, dp, UniformRandomProvider::nextDouble);
        d.forEachRemaining((double v) -> { dv[at[0]] = v; at[0]++; });
        check(at[0] == 3 && dv[0] == 0.0625 && dv[1] == 0.125 && dv[2] == 0.1875 && dp.doubles == 3 && d.estimateSize() == 0);
        check(!d.tryAdvance((double v) -> { throw new AssertionError(); }));
        Port source = new Port(10);
        Port rng = new Port(0);
        SplittableUniformRandomProvider[] refs = new SplittableUniformRandomProvider[3]; at[0] = 0;
        Spliterator<SplittableUniformRandomProvider> r = new UniformRandomProviderSupport.ProviderSplitsSpliterator(0, 3, source, rng);
        r.forEachRemaining(v -> { refs[at[0]] = v; at[0]++; });
        check(at[0] == 3 && r.estimateSize() == 0 && rng.splits == 3 && source.splits == 0);
        check(refs[0] != refs[1] && refs[1] != refs[2] && refs[0] != refs[2] && refs[2] == rng.child && rng.lastSource == source);
        check(!r.tryAdvance(v -> { throw new AssertionError(); }));
    }
    static void abruptIntAndReferenceBulk() {
        IllegalStateException sentinel = new IllegalStateException("bulk sentinel");
        Port p = new Port(0);
        Spliterator.OfInt i = new UniformRandomProviderSupport.ProviderIntsSpliterator(0, 3, p, UniformRandomProvider::nextInt);
        int[] count = {0};
        boolean caught = false;
        try { i.forEachRemaining((int v) -> { count[0]++; throw sentinel; }); }
        catch (IllegalStateException e) { caught = e == sentinel; }
        check(caught && count[0] == 1 && p.ints == 1 && i.estimateSize() == 0);
        i.forEachRemaining((int v) -> count[0]++);
        check(count[0] == 1 && p.ints == 1);
        Port source = new Port(10);
        Port rng = new Port(0);
        Spliterator<SplittableUniformRandomProvider> r = new UniformRandomProviderSupport.ProviderSplitsSpliterator(0, 3, source, rng);
        caught = false;
        try { r.forEachRemaining(v -> { count[0]++; check(v == rng.child); throw sentinel; }); }
        catch (IllegalStateException e) { caught = e == sentinel; }
        check(caught && count[0] == 2 && rng.splits == 1 && source.splits == 0 && r.estimateSize() == 0);
        r.forEachRemaining(v -> count[0]++);
        check(count[0] == 2 && rng.splits == 1);
    }
    static void doubleSplitTraversal() {
        Port p = new Port(0);
        Spliterator.OfDouble parent = new UniformRandomProviderSupport.ProviderDoublesSpliterator(0, 4, p, UniformRandomProvider::nextDouble);
        Spliterator.OfDouble child = parent.trySplit();
        check(child != null && child != parent && child.estimateSize() == 2 && parent.estimateSize() == 2 && p.splits == 1 && p.doubles == 0);
        Port splitPort = p.child;
        double[] childValues = {0, 0};
        double[] parentValues = {0, 0};
        int[] at = {0};
        child.forEachRemaining((double v) -> { childValues[at[0]] = v; at[0]++; });
        check(at[0] == 2 && childValues[0] == 6.3125 && childValues[1] == 6.375 && splitPort.doubles == 2 && p.doubles == 0);
        at[0] = 0;
        parent.forEachRemaining((double v) -> { parentValues[at[0]] = v; at[0]++; });
        check(at[0] == 2 && parentValues[0] == 0.0625 && parentValues[1] == 0.125 && p.doubles == 2 && child.estimateSize() == 0 && parent.estimateSize() == 0);
    }

    public static int run() {
        factoryValidation();
        uniformZeroAndShortCircuit();
        successfulBulkTraversal();
        abruptIntAndReferenceBulk();
        doubleSplitTraversal();
        factories();
        uniformFactories();
        inheritedSplitSamplers();
        unboundedSplitFactories();
        cursorMetadata();
        nullEvenExhausted();
        abruptCommitsAndReentry();
        splitting();
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
