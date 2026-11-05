public class SyncIntegerArrayProbe {
    static Object[] shared;
    static void require(boolean condition) { if (!condition) throw new AssertionError(); }
    public static void main(String[] args) {
        shared = new Object[]{-1, 1, 3};
        Object[] alias = shared;
        Object saved = shared[1];
        require(shared[0].getClass() == Integer.class);
        require(shared[0].getClass().getName().equals("java.lang.Integer"));
        require(((Integer) shared[0]).intValue() == -1 && ((Integer) saved).intValue() == 1);
        require(shared[0] == Integer.valueOf(-1) && saved == Integer.valueOf(1));
        System.out.println("sync|class=java.lang.Integer|values=-1,1,3|cached=true");
        shared[1] = 3;
        require(alias == shared && alias[1] == Integer.valueOf(3));
        require(saved == Integer.valueOf(1) && ((Integer) saved).intValue() == 1);
        Object fresh = new Integer(1);
        require(fresh != saved && fresh.equals(saved) && fresh.getClass() == Integer.class);
        System.out.println("sync-alias|updated=3|saved=1|fresh-distinct=true");
        shared = new Object[]{-128, 127};
        require(shared != alias && alias[1] == Integer.valueOf(3));
        require(shared[0] == Integer.valueOf(-128) && shared[1] == Integer.valueOf(127));
        System.out.println("sync-rebind|old=3|new=-128,127|cached=true");
    }
}
