public final class RawComparableCaller {
    public static final class Trace {
        private int events;

        public int events() {
            return events;
        }

        public void add(int event) {
            events = 10 * events + event;
        }
    }

    public static final class Part implements Comparable<Part> {
        private final Trace trace;
        private final int result;

        public Part(Trace trace, int result) {
            this.trace = trace;
            this.result = result;
        }

        @Override
        public int compareTo(Part right) {
            trace.add(7);
            return right == null ? 421 : result;
        }
    }

    public static Object makePart(Trace trace, int result) {
        Part part = new Part(trace, result);
        Object retained = part;
        return retained;
    }

    private static Object argument(Trace trace, Object value) {
        trace.add(9);
        return value;
    }

    @SuppressWarnings({"rawtypes", "unchecked"})
    public static int compare(Trace trace, Object left, Object right) {
        return ((java.lang.Comparable) left).compareTo(argument(trace, right));
    }
}
