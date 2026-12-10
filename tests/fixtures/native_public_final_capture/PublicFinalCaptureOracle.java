public final class PublicFinalCaptureOracle {
    private static final StringBuilder trace = new StringBuilder();

    private static final class Payload {
        final String label;
        Payload(String label) { this.label = label; }
        @Override public boolean equals(Object other) {
            trace.append(label).append(other == null ? ":null;" : ":value;");
            return true;
        }
        @Override public int hashCode() {
            trace.append(label).append(":hash;");
            return 71;
        }
    }

    private static void row(String name, Object value) {
        System.out.println(name + "=" + value + "|" + trace);
        trace.setLength(0);
    }

    public static void main(String[] args) {
        Payload shared = new Payload("shared");
        PublicFinalCapture<Payload> first = new PublicFinalCapture<>(shared);
        row("sameOwner", first.equals(first));
        row("samePayload", first.equals(new PublicFinalCapture<>(shared)));
        row("payloadNull", first.equals(new PublicFinalCapture<Payload>(null)));
        row("hash", first.hashCode());
        PublicFinalCapture<?> left = new HiddenCapture("base", "left");
        PublicFinalCapture<?> right = new HiddenCapture("base", "right");
        row("equalHidden", left.equals(right));
        row("differentClass", left.equals(new PublicFinalCapture<>("base")));
        row("hashHidden", left.hashCode());
    }
}
