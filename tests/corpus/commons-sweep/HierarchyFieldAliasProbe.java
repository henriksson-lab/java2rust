public class HierarchyFieldAliasProbe {
    static class Base { int value; }
    static class Left extends Base {}
    static class Right extends Base {}
    static Base upLeft(Left value) { return value; }
    static Base upRight(Right value) { return value; }
    public static int run() {
        Left original = new Left();
        Base alias = upLeft(original);
        alias.value = 17;
        if (alias != original || original.value != 17) return 1;
        Right other = new Right();
        Base second = upRight(other);
        second.value = 23;
        if (second != other || other.value != 23 || original.value != 17) return 2;
        alias.value += 2;
        if (original.value != 19 || second.value != 23) return 3;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
