public enum EnumSourceSamFieldProbe {
    FIRST(2), ALIAS(FIRST);

    interface Op { int apply(int x); }
    final Op fixed;
    Op callback;
    int count;
    static int defaults;

    EnumSourceSamFieldProbe(int seed) {
        noteDefaults();
        this.fixed = x -> {
            if (x < 0) {
                this.callback = null;
                return this.count;
            }
            this.count += x;
            return this.count;
        };
        this.callback = fixed;
        this.count = seed;
    }

    EnumSourceSamFieldProbe(EnumSourceSamFieldProbe alias) {
        noteDefaults();
        this.fixed = alias.fixed;
        this.callback = alias.callback;
        this.count = alias.count;
    }

    void noteDefaults() {
        if (fixed == null && callback == null && count == 0) {
            defaults++;
        }
    }

    Op assignCallback(Op next) { return this.callback = next; }

    static void check(String label, boolean valid) {
        if (!valid) { throw new AssertionError(label); }
        System.out.println(label + ":true");
    }

    public static void main(String[] args) {
        check("defaults", defaults == 2);
        check("alias", FIRST.fixed == ALIAS.fixed && FIRST.callback == ALIAS.callback);
        int shared = ALIAS.callback.apply(3);
        check("shared", shared == 5 && FIRST.count == 5 && ALIAS.count == 2);
        Op next = x -> x * 2;
        Op assigned = ALIAS.assignCallback(next);
        check("assigned", assigned == next && ALIAS.callback == assigned
                && assigned.apply(4) == 8 && FIRST.callback == FIRST.fixed);
        Op cleared = ALIAS.assignCallback(null);
        check("null", cleared == null && ALIAS.callback == null);
        boolean npe = false;
        try { ALIAS.callback.apply(1); }
        catch (NullPointerException expected) { npe = true; }
        check("npe", npe);
        Op saved = FIRST.callback;
        int reentered = FIRST.callback.apply(-1);
        check("reentry", reentered == 5 && FIRST.callback == null
                && saved == FIRST.fixed && ALIAS.fixed == saved);
        int resumed = ALIAS.fixed.apply(2);
        check("saved", resumed == 7 && FIRST.count == 7 && ALIAS.count == 2
                && FIRST.fixed == ALIAS.fixed);
    }
}
