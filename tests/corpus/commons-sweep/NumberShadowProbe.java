class Number { }
public class NumberShadowProbe {
    public static class Native extends java.lang.Number {
        private int value;
        public int intValue() { return value; }
        public long longValue() { return value; }
        public float floatValue() { return value; }
        public double doubleValue() { return value; }
    }
    public static Native make() {
        Native owner = new Native();
        Native alias = owner;
        alias.value = 3;
        return owner;
    }
    public static void main(String[] args) { System.out.println(make().intValue()); }
}
