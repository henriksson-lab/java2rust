public class PrimitiveBodyProbe {
    private static final int LIMIT = -2;
    private int count;
    private boolean flag;
    private char unit;
    public int get() { return count; }
    public void set(int value) { count = value; }
    public boolean has() { return count > 0 || count == LIMIT; }
    public int shadow(int count) { int next = count + 1; return next + this.count; }
    public int negative() { return -count; }
    public int constant() { return LIMIT; }
    public boolean skip(boolean skip) { return skip || count > 0; }
    public void setFlag(boolean flag) { this.flag = flag; }
    public boolean flag() { return flag; }
    public void setUnit(char unit) { this.unit = unit; }
    public char unit() { return unit; }
    public static void main(String[] args) {
        PrimitiveBodyProbe value = new PrimitiveBodyProbe();
        for (int count : new int[] {Integer.MIN_VALUE, -2, -1, 0, 1, 2, Integer.MAX_VALUE}) {
            value.set(count); value.setFlag(count > 0); value.setUnit('\ud800');
            System.out.println(value.get()+":"+value.has()+":"+value.shadow(5)+":"+value.negative()+":"+value.constant()+":"+value.skip(true)+":"+value.flag()+":"+(int)value.unit());
        }
        try { ((PrimitiveBodyProbe)null).constant(); throw new AssertionError("missing null check"); }
        catch (NullPointerException expected) { System.out.println("null=NullPointerException"); }
    }
}
