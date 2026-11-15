package classview;

class Token {}
class Vessel<T> {
    private final T token;
    private int value;
    Vessel(T token, int value) { this.token = token; this.value = value; }
    public int get() { return value; }
    public void bump() { value++; }
}

public class SourceClassExistentialViewProbe {
    static Vessel<?> hide(Vessel<Token> original) { return original; }
    static Vessel<?> maybe(boolean present, Vessel<Token> original) {
        return present ? original : null;
    }
    public static int run() {
        Vessel<Token> typed = new Vessel<Token>(new Token(), 1);
        Vessel<?> view = hide(typed);
        Vessel<?> alias = view;
        if (view != alias || view != typed) return 1;
        typed.bump();
        if (view.get() != 2) return 2;
        alias.bump();
        if (typed.get() != 3) return 3;
        Vessel<?> absent = maybe(false, typed);
        if (absent != null) return 4;
        Vessel<?> present = maybe(true, typed);
        if (present != view || present.get() != 3) return 5;
        Vessel<?> other = hide(new Vessel<Token>(new Token(), 3));
        if (other == view) return 6;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
