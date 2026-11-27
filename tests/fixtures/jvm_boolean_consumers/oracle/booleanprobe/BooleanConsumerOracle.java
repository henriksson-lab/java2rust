package booleanprobe;

public class BooleanConsumerOracle {
    private static void reset(BooleanProbe probe, Boolean value) {
        probe.value = value;
        probe.other = value;
        probe.effects = 0;
        probe.receiverCalls = 0;
        probe.clearAt = 0;
        probe.effectValue = true;
        probe.failure = null;
    }
    private static String invoke(BooleanProbe probe, String name, boolean gate) {
        try {
            switch (name) {
                case "off": return String.valueOf(probe.off());
                case "on": return String.valueOf(probe.on());
                case "direct": return String.valueOf(probe.direct());
                case "negated": return String.valueOf(probe.negated());
                case "and": return String.valueOf(probe.lazyAnd(gate));
                case "or": return String.valueOf(probe.lazyOr(gate));
                case "reads": return String.valueOf(probe.independentReads());
                case "receiver": return String.valueOf(probe.lazyNullReceiver(gate));
                case "loop": return String.valueOf(probe.loop());
                default: throw new AssertionError(name);
            }
        } catch (RuntimeException error) {
            return error.getClass().getName();
        }
    }
    public static void main(String[] args) {
        BooleanProbe probe = new BooleanProbe();
        Boolean[] values = {null, Boolean.FALSE, Boolean.TRUE};
        for (int index = 0; index < values.length; index++) {
            reset(probe, values[index]);
            System.out.println("basic-" + index + "=" + invoke(probe, "off", false) + ":" + invoke(probe, "on", false) + ":" + invoke(probe, "direct", false) + ":" + invoke(probe, "negated", false) + ":" + (probe.value == values[index]));
        }
        reset(probe, null);
        System.out.println("skip-null=" + invoke(probe,"and",false) + ":" + invoke(probe,"or",true) + ":" + probe.effects);
        reset(probe, Boolean.FALSE);
        System.out.println("lazy-false=" + invoke(probe,"and",true) + ":" + probe.effects + ":" + invoke(probe,"or",false) + ":" + probe.effects);
        reset(probe, Boolean.TRUE);
        System.out.println("lazy-true=" + invoke(probe,"or",false) + ":" + probe.effects + ":" + invoke(probe,"and",true) + ":" + probe.effects);
        reset(probe, Boolean.TRUE);
        RuntimeException retained = new IllegalStateException("retained");
        probe.failure = retained;
        try { probe.lazyAnd(true); throw new AssertionError(); }
        catch (RuntimeException error) { System.out.println("effect-throw=" + (error == retained) + ":" + probe.effects); }
        reset(probe, Boolean.TRUE);
        probe.clearAt = 2;
        System.out.println("two-reads=" + invoke(probe,"reads",false) + ":" + probe.receiverCalls + ":" + (probe.value == null));
        reset(probe, null);
        System.out.println("one-read=" + invoke(probe,"reads",false) + ":" + probe.receiverCalls);
        reset(probe, Boolean.TRUE);
        System.out.println("null-receiver=" + invoke(probe,"receiver",false) + ":" + probe.receiverCalls + ":" + invoke(probe,"receiver",true) + ":" + probe.receiverCalls);
        reset(probe, null);
        System.out.println("refs-null=" + probe.referenceIdentity() + ":" + probe.nullableReference());
        reset(probe, Boolean.TRUE);
        probe.other = Boolean.FALSE;
        System.out.println("refs-distinct=" + probe.referenceIdentity() + ":" + probe.nullableReference());
        reset(probe, Boolean.FALSE);
        System.out.println("loop-false=" + invoke(probe,"loop",false));
        reset(probe, Boolean.TRUE);
        System.out.println("loop-true=" + invoke(probe,"loop",false));
        reset(probe, null);
        System.out.println("loop-null=" + invoke(probe,"loop",false));
    }
}
