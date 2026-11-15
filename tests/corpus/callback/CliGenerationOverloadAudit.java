package cligeneration;
import java.util.function.Supplier;
class Item {
    int value;
    Item(int value) { this.value=value; }
}
class State {
    int calls;
    final Item value;
    State(int value) { this.value=new Item(value); }
    Item next() { calls++; return value; }
}
public class CliGenerationOverloadAudit {
    static <T> T get(boolean present,T value,T fallback) {
        return present ? value : fallback;
    }
    static <T> T get(boolean present,T value,Supplier<T> fallback) {
        return present ? value : fallback.get();
    }
    static <T> T forward(boolean present,T value,Supplier<T> fallback) {
        return get(present,value,fallback);
    }
    static String text(String value,String fallback) {
        return text(value,()->fallback);
    }
    static String text(String value,Supplier<String> fallback) {
        return value!=null ? value : fallback.get();
    }
    public static int run() {
        Item present=new Item(7);
        State state=new State(9);
        Supplier<Item> lazy=()->state.next();
        Item first=get(true,present,lazy);
        if (first!=present || state.calls!=0 || first.value!=7) return 1;
        Item second=forward(false,present,lazy);
        if (state.calls!=1 || second!=state.value || second==present) return 2;
        Item alias=second;
        alias.value=11;
        if (state.value.value!=11 || present.value!=7) return 3;
        Item third=get(false,present,lazy);
        if (state.calls!=2 || third!=second || third.value!=11) return 4;
        Item eager=get(false,present,state.value);
        if (state.calls!=2 || eager!=second) return 5;
        if (!"fallback".equals(text(null,"fallback"))) return 6;
        if (!"present".equals(text("present",()->"unused"))) return 7;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
