import java.util.function.Supplier;

public class CallbackCaptureReplayProbe {
    interface Base { int touch(); }
    interface Child extends Base { }
    interface Getter<T> { T get(); }

    static class Counter implements Child {
        int calls;
        public int touch() { return ++calls; }
    }

    static Getter<Child> sourceNullable(Child child, int[] draws) {
        return () -> ++draws[0] % 2 == 0 ? null : child;
    }

    static Getter<Base> sourceBase(Child child, int[] draws) {
        return () -> { ++draws[1]; return child; };
    }

    static Supplier<Child> nativeNullable(Child child, int[] draws) {
        return () -> ++draws[2] % 2 == 0 ? null : child;
    }

    static Supplier<Base> nativeBase(Child child, int[] draws) {
        return () -> { ++draws[3]; return child; };
    }

    public static int run() {
        Counter counter = new Counter();
        Child child = counter;
        Child original = child;
        int[] draws = {0, 0, 0, 0};
        Getter<Child> source = sourceNullable(child, draws);
        Getter<Base> sourceWide = sourceBase(child, draws);
        Supplier<Child> nativeValue = nativeNullable(child, draws);
        Supplier<Base> nativeWide = nativeBase(child, draws);
        if (draws[0] != 0 || draws[1] != 0 || draws[2] != 0 || draws[3] != 0 || counter.calls != 0) return 1;

        Getter<Child> sourceAlias = source;
        Getter<Base> sourceWideAlias = sourceWide;
        Supplier<Child> nativeAlias = nativeValue;
        Supplier<Base> nativeWideAlias = nativeWide;
        if (sourceAlias != source || sourceWideAlias != sourceWide) return 2;
        if (nativeAlias != nativeValue || nativeWideAlias != nativeWide) return 3;
        source = null;
        sourceWide = null;
        nativeValue = null;
        nativeWide = null;
        child = null;

        Child first = sourceAlias.get();
        if (first != original || draws[0] != 1) return 4;
        if (first.touch() != 1 || counter.calls != 1) return 5;
        if (sourceAlias.get() != null || draws[0] != 2 || counter.calls != 1) return 6;
        Child third = sourceAlias.get();
        if (third != first || third != original || draws[0] != 3) return 7;
        if (third.touch() != 2 || counter.calls != 2) return 8;

        Base wideFirst = sourceWideAlias.get();
        Base wideSecond = sourceWideAlias.get();
        if (wideFirst != original || wideSecond != wideFirst || draws[1] != 2) return 9;
        if (wideFirst.touch() != 3 || wideSecond.touch() != 4 || counter.calls != 4) return 10;

        Child nativeFirst = nativeAlias.get();
        if (nativeFirst != original || draws[2] != 1) return 11;
        if (nativeFirst.touch() != 5 || counter.calls != 5) return 12;
        if (nativeAlias.get() != null || draws[2] != 2 || counter.calls != 5) return 13;
        Child nativeThird = nativeAlias.get();
        if (nativeThird != nativeFirst || nativeThird != third || draws[2] != 3) return 14;
        if (nativeThird.touch() != 6 || counter.calls != 6) return 15;

        Base nativeWideFirst = nativeWideAlias.get();
        Base nativeWideSecond = nativeWideAlias.get();
        if (nativeWideFirst != original || nativeWideSecond != wideFirst || draws[3] != 2) return 16;
        if (nativeWideFirst.touch() != 7 || nativeWideSecond.touch() != 8 || counter.calls != 8) return 17;
        if (draws[0] != 3 || draws[1] != 2 || draws[2] != 3 || draws[3] != 2) return 18;
        if (source != null || sourceWide != null || nativeValue != null || nativeWide != null || child != null) return 19;
        return 0;
    }

    public static void main(String[] args) { System.out.println(run()); }
}
