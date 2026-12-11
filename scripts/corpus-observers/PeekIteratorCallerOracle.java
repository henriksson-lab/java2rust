public final class PeekIteratorCallerOracle {
    public static void main(String[] args) {
        System.out.println("interface-cache=" + PeekIteratorCaller.interfaceSharesCache());
        try {
            PeekIteratorCaller.interfaceRemove();
            System.out.println("interface-remove=returned");
        } catch (UnsupportedOperationException ex) {
            System.out.println("interface-remove=" + ex.getClass().getName());
        }
        System.out.println("null-backing=" + PeekIteratorCaller.retainsNullBacking());
        try {
            PeekIteratorCaller.nullBackingHasNext();
            System.out.println("null-has-next=returned");
        } catch (NullPointerException ex) {
            System.out.println("null-has-next=" + ex.getClass().getName() + "|" + ex.getMessage());
        }
    }
}
