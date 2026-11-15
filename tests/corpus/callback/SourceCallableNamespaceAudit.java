package callablenamespace;
interface Fn { int apply(int value); }
interface FnMut { int apply(int value); }
interface FnOnce { int apply(int value); }
public class SourceCallableNamespaceAudit {
    public static int run() {
        Fn first = value -> value+1;
        FnMut second = value -> value*3;
        FnOnce third = value -> value-2;
        if (first.apply(4)!=5) return 1;
        if (second.apply(4)!=12) return 2;
        if (third.apply(4)!=2) return 3;
        if (first==null || second==null || third==null) return 4;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
