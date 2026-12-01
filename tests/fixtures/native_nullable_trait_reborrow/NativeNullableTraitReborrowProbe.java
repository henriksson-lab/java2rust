public class NativeNullableTraitReborrowProbe {
    interface Provider {
        long nextLong();
        void touch();
    }

    static class Left implements Provider {
        long state;
        int touches;
        public long nextLong() { state++; return state; }
        public void touch() { touches++; }
    }

    static class Right implements Provider {
        long state;
        int touches;
        public long nextLong() { state += 10; return state; }
        public void touch() { touches++; }
    }

    static int calls;
    static int tags;
    static int order;

    static void check(boolean value) {
        if (!value) { throw new AssertionError(); }
    }

    static int argument() {
        tags++;
        order = order * 10 + 1;
        return 0;
    }

    static long helper(Provider p, int tag) {
        calls++;
        order = order * 10 + 2;
        p.touch();
        return p.nextLong() + tag;
    }

    static void exercise(boolean flag) {
        Left left = new Left();
        Right right = new Right();
        Left leftAlias = left;
        Right rightAlias = right;
        Provider p = flag ? left : right;
        long first = helper(p, argument());
        long second = helper(p, argument());
        check(first == (flag ? 1 : 10));
        check(second == (flag ? 2 : 20));
        check(left == leftAlias && right == rightAlias);
        check(leftAlias.state == (flag ? 2 : 0));
        check(rightAlias.state == (flag ? 0 : 20));
        check(leftAlias.touches == (flag ? 2 : 0));
        check(rightAlias.touches == (flag ? 0 : 2));
    }

    static long forward(Provider p) {
        long first = helper(p, argument());
        long second = helper(p, argument());
        return first + second;
    }

    static void nullableConversion(boolean flag) {
        Left optional = flag ? new Left() : null;
        if (optional != null) {
            Provider local = optional;
            long before = optional.state;
            long value = helper(local, argument());
            check(value == before + 1);
            check(optional.state == before + 1 && optional.touches == 1);
        }
    }

    public static int run() {
        calls = 0;
        tags = 0;
        order = 0;
        exercise(true);
        exercise(false);
        boolean caught = false;
        try {
            helper(null, argument());
        } catch (NullPointerException expected) {
            caught = true;
        }
        check(caught && calls == 5 && tags == 5 && order == 1212121212);
        order = 0;
        Left borrowed = new Left();
        Provider forwarding = borrowed;
        check(forward(forwarding) == 3);
        check(borrowed.state == 2 && borrowed.touches == 2);
        check(calls == 7 && tags == 7 && order == 1212);
        caught = false;
        try {
            forward(null);
        } catch (NullPointerException expected) {
            caught = true;
        }
        check(caught && calls == 8 && tags == 8 && order == 121212);
        check(borrowed.state == 2 && borrowed.touches == 2);
        calls = 0;
        tags = 0;
        order = 0;
        nullableConversion(true);
        check(calls == 1 && tags == 1 && order == 12);
        nullableConversion(false);
        check(calls == 1 && tags == 1 && order == 12);
        return 0;
    }

    public static void main(String[] args) {
        System.out.println(run());
    }
}
