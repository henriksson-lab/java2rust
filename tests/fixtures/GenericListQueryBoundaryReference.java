public final class GenericListQueryBoundaryReference {
    private static void check(boolean valid) {
        if (!valid) throw new AssertionError();
    }

    public static void main(String[] args) {
        var bag = new GenericListQueryBoundary.Bag<GenericListQueryBoundary.Key>();
        var failure = new IllegalStateException("query");
        var first = new GenericListQueryBoundary.Key(bag, 0, failure);
        var second = new GenericListQueryBoundary.Key(bag, 1, failure);
        bag.add(first);
        bag.add(second);
        check(bag.has(second) && bag.index(first) == 0 && bag.index(second) == 1);
        second.enableFailure();
        try {
            bag.forwarded(second);
            throw new AssertionError();
        } catch (IllegalStateException thrown) {
            check(failure == thrown && bag.size() == 2);
        }
        try {
            bag.scan();
            throw new AssertionError();
        } catch (IllegalStateException thrown) {
            check(failure == thrown && bag.size() == 2);
        }

        var strings = new GenericListQueryBoundary.Bag<String>();
        strings.add(null);
        strings.add(new String("abc"));
        check(strings.index(null) == 0);
        check(strings.forwarded(new String("abc")) == 1);
        check(strings.index(new String("xyz")) == -1);
        strings.scan();
        System.out.println(0);
    }
}
