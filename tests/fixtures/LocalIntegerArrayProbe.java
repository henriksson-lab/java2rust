public class LocalIntegerArrayProbe {
    static void require(boolean condition) { if (!condition) throw new AssertionError(); }
    public static void main(String[] args) {
        Object[] values = new Object[]{-1, 1, 3};
        Object[] alias = values;
        Object saved = values[1];
        require(values[0].getClass() == Integer.class);
        require(values[0].getClass().getName().equals("java.lang.Integer"));
        require(((Integer) values[0]).intValue() == -1 && ((Integer) saved).intValue() == 1);
        require(values[0] == Integer.valueOf(-1) && saved == Integer.valueOf(1));
        System.out.println("local|class=java.lang.Integer|values=-1,1,3|cached=true");
        values[1] = 3;
        require(alias == values && alias[1] == Integer.valueOf(3));
        require(saved == Integer.valueOf(1) && ((Integer) saved).intValue() == 1);
        Object fresh = new Integer(1);
        require(fresh != saved && fresh.equals(saved) && fresh.getClass() == Integer.class);
        System.out.println("local-alias|updated=3|saved=1|fresh-distinct=true");
        values = new Object[]{-128, 127};
        require(values != alias && alias[1] == Integer.valueOf(3));
        require(values[0] == Integer.valueOf(-128) && values[1] == Integer.valueOf(127));
        System.out.println("local-rebind|old=3|new=-128,127|cached=true");
    }
}
