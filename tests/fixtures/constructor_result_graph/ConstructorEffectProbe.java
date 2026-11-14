class EffectParent {
    EffectParent() { throw new IllegalStateException(); }
}
class EffectImplicit extends EffectParent {}
class EffectExplicit extends EffectParent {
    EffectExplicit() {}
}
class EffectDelegating extends EffectParent {
    EffectDelegating() { this(1); }
    EffectDelegating(int value) {}
}
public class ConstructorEffectProbe {
    static EffectImplicit makeImplicit() { return new EffectImplicit(); }
    static EffectExplicit makeExplicit() { return new EffectExplicit(); }
    static EffectDelegating makeDelegating() { return new EffectDelegating(); }
    static int implicit() {
        try { makeImplicit(); return 4; }
        catch (IllegalStateException error) { return 0; }
    }
    static int explicit() {
        try { makeExplicit(); return 4; }
        catch (IllegalStateException error) { return 0; }
    }
    static int delegating() {
        try { makeDelegating(); return 4; }
        catch (IllegalStateException error) { return 0; }
    }
    public static void main(String[] args) {
        System.out.println(implicit());
        System.out.println(explicit());
        System.out.println(delegating());
    }
}
