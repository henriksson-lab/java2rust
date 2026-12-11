package htsjdk.samtools.util;

public final class RawComparableTupleBoundary {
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
        private final int event;
        private final int id;
        private final int unequal;

        public Part(Trace trace, int event, int id, int unequal) {
            this.trace = trace;
            this.event = event;
            this.id = id;
            this.unequal = unequal;
        }

        @Override
        public int compareTo(Part right) {
            trace.add(event);
            return id == right.id ? 0 : unequal;
        }
    }

    public static Object makePart(Trace trace, int event, int id, int unequal) {
        Part part = new Part(trace, event, id, unequal);
        Object retained = part;
        return retained;
    }

    private static Object argument(Trace trace, Object right) {
        trace.add(9);
        return right;
    }

    @SuppressWarnings({"rawtypes", "unchecked"})
    public static int compare(Trace trace, Object left, Object right) {
        return ((Comparable) left).compareTo(argument(trace, right));
    }
}
