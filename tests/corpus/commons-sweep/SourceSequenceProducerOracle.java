import java.util.regex.*;
import java.util.function.*;
// Independent original-JVM consumer; only producer declarations are translated.
public class SourceSequenceProducerOracle {
    static void observe(String tag, Supplier<Object> action) {
        try { System.out.println(tag + "=" + action.get()); }
        catch (Throwable error) { System.out.println(tag + "=" + error.getClass().getSimpleName() + ":" + error.getMessage()); }
    }
    static void exercise(CharSequence source, Supplier<String> trace, IntConsumer flags,
                         Runnable change, IntSupplier reads) {
        Matcher matcher = SourceSequenceProducerProbe.pattern().matcher(source);
        System.out.println("created=" + trace.get());
        System.out.println("find=" + matcher.find());
        System.out.println("reads=" + reads.getAsInt());
        System.out.println("find-trace=" + trace.get());
        System.out.println("group=" + matcher.group(1));
        change.run();
        System.out.println("live-group=" + matcher.group(1));
        System.out.println("group-trace=" + trace.get());
        flags.accept(1);
        observe("null-text", () -> source.toString() == null);
        observe("null-no-match", () -> Pattern.compile("z").matcher(source).replaceAll("q") == null);
        flags.accept(2);
        observe("null-slice", () -> matcher.group());
        flags.accept(4);
        observe("length-error", () -> Pattern.compile(".").matcher(source));
        flags.accept(8);
        observe("read-error", () -> Pattern.compile(".").matcher(source).find());
        flags.accept(0);
        System.out.println("final-trace=" + trace.get());
    }
    public static void main(String[] args) throws Exception {
        SourceSequenceProducerProbe.Local local = SourceSequenceProducerProbe.local();
        exercise(local, () -> SourceSequenceProducerProbe.traceLocal(local),
            flags -> SourceSequenceProducerProbe.flagsLocal(local, flags),
            () -> SourceSequenceProducerProbe.changeLocal(local), () -> SourceSequenceProducerProbe.readsLocal(local));
        Thread worker = new Thread(() -> {
            SourceSequenceProducerProbe.Sync shared = SourceSequenceProducerProbe.shared();
            exercise(shared, () -> SourceSequenceProducerProbe.traceSync(shared),
                flags -> SourceSequenceProducerProbe.flagsSync(shared, flags),
                () -> SourceSequenceProducerProbe.changeSync(shared), () -> SourceSequenceProducerProbe.readsSync(shared));
        });
        worker.start(); worker.join();
    }
}
