import java.util.function.Function;
import java.util.function.UnaryOperator;

public class NativeSourceSamViewProbe {
    interface SourceArrayRank extends UnaryOperator<double[]> {
        double[] apply(double[] values);
    }
    static class Actor implements SourceArrayRank {
        int calls;
        double[] lastInput;
        Actor() { actorCreations++; }
        public double[] apply(double[] values) {
            calls++;
            lastInput = values;
            int size = values.length;
            if (size != 0) values[0] += calls;
            return values;
        }
    }
    static class Holder {
        Function<double[], double[]> function;
        Holder(Function<double[], double[]> function) { this.function = function; }
    }
    static int events;
    static int receiverReads;
    static int argumentReads;
    static int sourceReads;
    static int actorCreations;
    static boolean receiverThrows;
    static boolean argumentThrows;
    static Function<double[], double[]> receiverValue;
    static Actor sourceValue;
    static final IllegalStateException receiverFailure = new IllegalStateException("receiver");
    static final IllegalArgumentException argumentFailure = new IllegalArgumentException("argument");
    static void check(boolean condition) {
        if (!condition) throw new AssertionError();
    }
    static Function<double[], double[]> view(SourceArrayRank ranking) {
        return ranking;
    }
    static double[] through(Function<double[], double[]> function, double[] values) {
        return function.apply(values);
    }
    static Function<double[], double[]> receiver() {
        receiverReads++;
        if (receiverThrows) throw receiverFailure;
        return receiverValue;
    }
    static Function<double[], double[]> argument() {
        argumentReads++;
        if (argumentThrows) throw argumentFailure;
        return null;
    }
    static Actor sourceReceiver() {
        sourceReads++;
        if (receiverThrows) throw receiverFailure;
        return sourceValue;
    }
    public static int run() {
        Actor actor = new Actor();
        SourceArrayRank ranking = actor;
        UnaryOperator<double[]> unary = ranking;
        Function<double[], double[]> function = ranking;
        check(function == ranking && unary == ranking && function == unary && ranking == actor);
        double[] data = {3, 1};
        check(function.apply(data) == data && actor.calls == 1 && data[0] == 4);
        check(unary.apply(data) == data && actor.calls == 2 && data[0] == 6);
        check(ranking.apply(data) == data && actor.calls == 3 && data[0] == 9);
        boolean nullInput = false;
        try { function.apply(null); }
        catch (NullPointerException expected) { nullInput = true; }
        check(nullInput && actor.calls == 4 && actor.lastInput == null && data[0] == 9);

        Function<double[], double[]> before = values -> {
            events = events * 10 + 1;
            values[0] = 2;
            return values;
        };
        Function<double[], double[]> after = values -> {
            events = events * 10 + 2;
            values[1] += 10;
            return values;
        };
        Function<double[], double[]> composed = function.compose(before).andThen(after);
        check(composed.apply(data) == data && events == 12 && actor.calls == 5);
        check(data[0] == 7 && data[1] == 11 && actor.lastInput == data);
        boolean nullBefore = false;
        try { function.compose(null); }
        catch (NullPointerException expected) { nullBefore = true; }
        boolean nullAfter = false;
        try { function.andThen(null); }
        catch (NullPointerException expected) { nullAfter = true; }
        check(nullBefore && nullAfter && actor.calls == 5 && events == 12);

        Function<double[], double[]> absent = values -> null;
        Function<double[], double[]> withAbsentResult = function.andThen(absent);
        check(withAbsentResult.apply(data) == null && actor.calls == 6 && data[0] == 13);
        Holder holder = new Holder(view(ranking));
        check(through(holder.function, data) == data && actor.calls == 7 && data[0] == 20);
        boolean nullThroughField = false;
        try { through(holder.function, null); }
        catch (NullPointerException expected) { nullThroughField = true; }
        check(nullThroughField && actor.calls == 8 && actor.lastInput == null);
        check(data[0] == 20 && data[1] == 11);

        Function<double[], double[]> beforeAbsent = values -> { events++; return null; };
        boolean absentInput = false;
        try { function.compose(beforeAbsent).andThen(after).apply(data); }
        catch (NullPointerException expected) { absentInput = true; }
        check(absentInput && events == 13 && actor.calls == 9 && actor.lastInput == null);
        check(data[0] == 20 && data[1] == 11);

        receiverValue = function;
        boolean nullGetterBefore = false;
        try { receiver().compose(null); }
        catch (NullPointerException expected) { nullGetterBefore = true; }
        boolean nullGetterAfter = false;
        try { receiver().andThen(null); }
        catch (NullPointerException expected) { nullGetterAfter = true; }
        check(nullGetterBefore && nullGetterAfter && receiverReads == 2 && actor.calls == 9);
        receiverValue = null;
        boolean nullReceiver = false;
        try { receiver().compose(null); }
        catch (NullPointerException expected) { nullReceiver = true; }
        check(nullReceiver && receiverReads == 3);
        receiverThrows = true;
        boolean sameReceiverFailure = false;
        try { receiver().andThen(null); }
        catch (IllegalStateException expected) { sameReceiverFailure = expected == receiverFailure; }
        check(sameReceiverFailure && receiverReads == 4);
        receiverThrows = false;
        argumentThrows = true;
        boolean argumentBeforeReceiverCheck = false;
        try { receiver().andThen(argument()); }
        catch (IllegalArgumentException expected) { argumentBeforeReceiverCheck = expected == argumentFailure; }
        check(argumentBeforeReceiverCheck && receiverReads == 5 && argumentReads == 1);
        check(actor.calls == 9 && events == 13);

        events = 0;
        Function<double[], double[]> directInterfaceBefore = ranking.compose(before);
        double[] a = {3, 1};
        check(directInterfaceBefore != ranking && directInterfaceBefore.apply(a) == a);
        check(actor.calls == 10 && a[0] == 12 && events == 1);
        Function<double[], double[]> directConcreteAfter = actor.andThen(after);
        double[] b = {3, 1};
        check(directConcreteAfter != actor && directConcreteAfter.apply(b) == b);
        check(actor.calls == 11 && b[0] == 14 && b[1] == 11 && events == 12);
        Function<double[], double[]> directConcreteBefore = actor.compose(before);
        double[] c = {3, 1};
        check(directConcreteBefore.apply(c) == c && actor.calls == 12 && c[0] == 14);
        check(events == 121);
        Function<double[], double[]> directInterfaceAfter = ranking.andThen(after);
        double[] d = {3, 1};
        check(directInterfaceAfter.apply(d) == d && actor.calls == 13);
        check(d[0] == 16 && d[1] == 11 && events == 1212);
        boolean directNullBefore = false;
        try { ranking.compose(null); }
        catch (NullPointerException expected) { directNullBefore = true; }
        boolean directNullAfter = false;
        try { actor.andThen(null); }
        catch (NullPointerException expected) { directNullAfter = true; }
        check(directNullBefore && directNullAfter && actor.calls == 13 && events == 1212);
        sourceValue = actor;
        Function<double[], double[]> sourceGetterView = sourceReceiver().compose(before);
        double[] e = {3, 1};
        check(sourceGetterView.apply(e) == e && sourceReads == 1 && actor.calls == 14);
        check(e[0] == 16 && events == 12121);
        receiverThrows = true;
        boolean sameSourceFailure = false;
        try { sourceReceiver().andThen(after); }
        catch (IllegalStateException expected) { sameSourceFailure = expected == receiverFailure; }
        check(sameSourceFailure && sourceReads == 2 && actor.calls == 14);
        receiverThrows = false;
        sourceValue = null;
        boolean sourceNullCreation = false;
        try { sourceReceiver().compose(null); }
        catch (NullPointerException expected) { sourceNullCreation = true; }
        check(sourceNullCreation && sourceReads == 3 && actor.calls == 14);
        boolean sourceArgumentBeforeReceiver = false;
        try { sourceReceiver().andThen(argument()); }
        catch (IllegalArgumentException expected) { sourceArgumentBeforeReceiver = expected == argumentFailure; }
        check(sourceArgumentBeforeReceiver && sourceReads == 4 && argumentReads == 2);
        events = 0;
        Function<double[], double[]> freshOwner = new Actor().compose(before);
        double[] f = {3, 1};
        check(freshOwner.apply(f) == f && f[0] == 3 && events == 1);
        check(actorCreations == 2 && actor.calls == 14);
        Function<int[], double[]> mixed = ranking.compose(
            (int[] integers) -> new double[]{integers[0]}
        ).andThen((double[] values) -> { values[0] += 100; return values; });
        int[] integers = {7};
        double[] mixedResult = mixed.apply(integers);
        check(mixedResult == actor.lastInput && mixedResult[0] == 122);
        check(actor.calls == 15 && integers[0] == 7);
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
