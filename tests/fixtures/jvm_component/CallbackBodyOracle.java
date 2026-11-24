public class CallbackBodyOracle {
    public static void main(String[] args) {
        CallbackBodyProbe probe = new CallbackBodyProbe(11);
        System.out.println("created=" + probe.get() + ":" + (int) probe.first() + ":" + probe.sum());
        char[] alias = probe.getUnits();
        alias[0] = '\ud800';
        System.out.println("alias=" + (alias == probe.getUnits()) + ":" + (int) probe.first() + ":" + probe.sum());
        probe.set(-3);
        probe.write('@');
        System.out.println("mutated=" + probe.get() + ":" + (int) probe.first() + ":" + probe.sum());
        StringBuilder shifts = new StringBuilder("shift=");
        int[] distances = {0, 1, 31, 32, 33, -1, Integer.MIN_VALUE, Integer.MAX_VALUE, 63};
        for (int i = 0; i < distances.length; i++) {
            if (i != 0) { shifts.append(':'); }
            shifts.append(probe.shift(distances[i]));
        }
        System.out.println(shifts);
        boolean orSkipped = probe.orLazy(true, null);
        boolean andSkipped = probe.andLazy(false, null);
        boolean orNull = false;
        boolean andNull = false;
        try { probe.orLazy(false, null); } catch (NullPointerException expected) { orNull = true; }
        try { probe.andLazy(true, null); } catch (NullPointerException expected) { andNull = true; }
        int before = probe.get();
        boolean orCalled = probe.orLazy(false, probe);
        boolean andCalled = probe.andLazy(true, probe);
        boolean orStillSkipped = probe.orLazy(true, probe);
        boolean andStillSkipped = probe.andLazy(false, probe);
        System.out.println("lazy=" + orSkipped + ":" + andSkipped + ":" + orNull + ":" + andNull + ":" + orCalled + ":" + andCalled + ":" + orStillSkipped + ":" + andStillSkipped + ":" + (probe.get() - before));
        System.out.println("composed=" + probe.classified('@') + ":" + probe.classified('A') + ":" + probe.classified('#') + ":" + probe.guarded('@') + ":" + probe.guarded('A') + ":" + probe.formatted('x', 'y') + ":" + probe.parsedPlus("41", 1));
        try { probe.parsedPlus("bad", 1); throw new AssertionError("missing parse failure"); }
        catch (NumberFormatException expected) { System.out.println("parse=" + expected.getClass().getName() + ":" + expected.getMessage()); }
        String label = probe.label();
        System.out.println("label=" + label + ":" + (label == probe.maybe(true)) + ":" + (probe.maybe(false) == null));
        probe.check(false);
        try {
            probe.check(true);
            throw new AssertionError("missing exception");
        } catch (IllegalArgumentException expected) {
            System.out.println("error=" + expected.getClass().getName() + ":" + expected.getMessage());
        }
        CallbackBodyProbe second = new CallbackBodyProbe(5);
        System.out.println("fresh=" + second.get() + ":" + (int) second.first() + ":" + (alias != second.getUnits()));
    }
}
