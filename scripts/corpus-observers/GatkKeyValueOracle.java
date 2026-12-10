import org.broadinstitute.hellbender.utils.KV;

public final class GatkKeyValueOracle {
    private static final StringBuilder calls = new StringBuilder();

    private static final class Payload {
        private final String label;
        private final int value;

        private Payload(String label, int value) {
            this.label = label;
            this.value = value;
        }

        @Override
        public boolean equals(Object other) {
            calls.append(label).append(".equals;");
            return other instanceof Payload && value == ((Payload) other).value;
        }

        @Override
        public int hashCode() {
            calls.append(label).append(".hash;");
            return value;
        }

        @Override
        public String toString() {
            calls.append(label).append(".text;");
            return label;
        }
    }

    private static void trace(String label, Object value) {
        System.out.println(label + "=" + value + "|" + calls);
        calls.setLength(0);
    }

    public static void main(String[] args) {
        Payload key = new Payload("key", 7);
        Payload value = new Payload("value", 11);
        KV<Payload, Payload> original = KV.of(key, value);
        KV<?, ?> alias = original;
        trace("getters", alias.getKey() == key && alias.getValue() == value);
        trace("same", original.equals(alias));
        trace("null", original.equals(null));
        trace("foreign", original.equals("foreign"));
        trace("generic", original.equals(KV.<Object, Object>of(
                new Payload("rightKey", 7), new Payload("rightValue", 11))));
        trace("shortCircuit", original.equals(KV.of(new Payload("different", 8), value)));
        trace("hash", original.hashCode());
        trace("text", original.toString());
        KV<Payload, Payload> empty = KV.of(null, null);
        trace("nullableGetters", empty.getKey() == null && empty.getValue() == null);
        trace("nullableEquals", empty.equals(KV.of(null, null)));
        trace("nullableHash", empty.hashCode());
        trace("nullableText", empty.toString());
        trace("mixed", KV.of(null, value).equals(KV.of(null, new Payload("equal", 11))));
    }
}
