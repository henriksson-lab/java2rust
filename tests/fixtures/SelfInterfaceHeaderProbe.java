interface SelfInterfaceHeaderParent { int get(); }
interface SelfInterfaceHeaderView extends SelfInterfaceHeaderParent {
    void set(int value);
    int touch();
}
interface SelfInterfaceHeaderWrong { int unrelated(); }
class SelfInterfaceHeaderBase {
    int value;
    int[] token;
    SelfInterfaceHeaderBase same() { return this; }
    void setBase(int next) { value = next; }
}
class SelfInterfaceHeaderSibling extends SelfInterfaceHeaderBase {}
class SelfInterfaceHeaderDerived extends SelfInterfaceHeaderBase implements SelfInterfaceHeaderView {
    SelfInterfaceHeaderDerived(int seed) { value = seed; token = new int[]{seed}; }
    public int get() { return value; }
    public void set(int next) { value = next; }
    public int touch() { return ++token[0]; }
    SelfInterfaceHeaderView view() { return this; }
    SelfInterfaceHeaderView saved;
    SelfInterfaceHeaderView hold(SelfInterfaceHeaderView value) { saved = value; return this; }
    SelfInterfaceHeaderView remembered() { return saved; }
    SelfInterfaceHeaderView passed() { return hold(this); }
    int tick() { value = 23; return 0; }
    int probe() { return SelfInterfaceHeaderProbe.read(this, tick()); }
}
public class SelfInterfaceHeaderProbe {
    static int read(SelfInterfaceHeaderView value, int ignored) { return value.get(); }
}
