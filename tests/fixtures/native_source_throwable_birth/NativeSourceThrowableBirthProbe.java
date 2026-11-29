public class NativeSourceThrowableBirthProbe {
    static class RootFault extends Exception {
        final String rootSeen;
        RootFault(Throwable cause) {
            super("birth", cause);
            rootSeen = getClass().getName();
        }
    }
    static class MiddleFault extends RootFault {
        final String middleSeen;
        MiddleFault(Throwable cause) {
            super(cause);
            middleSeen = getClass().getName();
        }
    }
    static final class LeafFault extends MiddleFault {
        final String leafSeen;
        LeafFault(Throwable cause) {
            super(cause);
            leafSeen = getClass().getName();
        }
    }
    public static int run() throws Exception {
        Exception cause = new Exception("cause");
        LeafFault leaf = new LeafFault(cause);
        RootFault parent = leaf;
        Throwable throwable = parent;
        Object object = throwable;
        String leafName = LeafFault.class.getName();
        if (!leafName.equals(leaf.rootSeen) || !leafName.equals(leaf.middleSeen) || !leafName.equals(leaf.leafSeen)) return 1;
        if (leaf.getClass() != LeafFault.class || parent.getClass() != LeafFault.class || throwable.getClass() != LeafFault.class || object.getClass() != LeafFault.class) return 2;
        if (parent != leaf || throwable != leaf || object != leaf) return 3;
        if (leaf.getCause() != cause || parent.getCause() != cause || throwable.getCause() != cause) return 4;
        if (!"birth".equals(throwable.getMessage())) return 5;
        boolean caughtSame = false;
        try { throw leaf; } catch (RootFault caught) {
            caughtSame = caught == parent && caught.getClass() == LeafFault.class && caught.getCause() == cause;
        }
        if (!caughtSame) return 6;
        MiddleFault middle = new MiddleFault(cause);
        if (!MiddleFault.class.getName().equals(middle.rootSeen) || !MiddleFault.class.getName().equals(middle.middleSeen)) return 7;
        RootFault root = new RootFault(null);
        if (!RootFault.class.getName().equals(root.rootSeen) || root.getCause() != null) return 8;
        LeafFault second = new LeafFault(cause);
        if (second == leaf || second.getClass() != LeafFault.class || second.getCause() != cause) return 9;
        return 0;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
