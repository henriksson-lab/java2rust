package booleanprobe;

public class BooleanProbe {
    public Boolean value;
    public Boolean other;
    public int receiverCalls;
    public int effects;
    public int clearAt;
    public boolean effectValue;
    public RuntimeException failure;

    public int off() {
        if (value != null && value) return 1;
        return 0;
    }
    public int on() {
        if (value == null || value) return 1;
        return 0;
    }
    public int direct() {
        if (value) return 1;
        return 0;
    }
    public int negated() {
        if (!value) return 1;
        return 0;
    }
    private boolean effect() {
        effects = effects + 1;
        if (failure != null) throw failure;
        return effectValue;
    }
    public int lazyAnd(boolean gate) {
        if (gate && value && effect()) return 1;
        return 0;
    }
    public int lazyOr(boolean gate) {
        if (gate || value || effect()) return 1;
        return 0;
    }
    private BooleanProbe holder() {
        receiverCalls = receiverCalls + 1;
        if (receiverCalls == clearAt) value = null;
        return this;
    }
    public int independentReads() {
        if (holder().value != null && holder().value) return 1;
        return 0;
    }
    private BooleanProbe nullHolder() {
        receiverCalls = receiverCalls + 1;
        return null;
    }
    public int lazyNullReceiver(boolean gate) {
        if (gate && nullHolder().value) return 1;
        return 0;
    }
    public int referenceIdentity() {
        if (value == other) return 1;
        return 0;
    }
    public int nullableReference() {
        if (value == null) return 1;
        return 0;
    }
    public int loop() {
        while (value) {
            effects = effects + 1;
            break;
        }
        return effects;
    }
}
