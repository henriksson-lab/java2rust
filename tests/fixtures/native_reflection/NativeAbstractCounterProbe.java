public class NativeAbstractCounterProbe {
    interface Counter {
        int bump();
    }

    static abstract class Base implements Counter {
        private int counter;

        public int bump() {
            return ++counter;
        }
    }

    static class Child extends Base {
    }

    public static int run() {
        Counter counter = new Child();
        Counter alias = counter;
        if (counter.bump() != 1) {
            return 1;
        }
        if (alias.bump() != 2) {
            return 2;
        }
        return 0;
    }
}
