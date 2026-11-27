public class TypeOperationOracle {
    private static java.lang.String failure(Runnable call) {
        try { call.run(); return "MISSING"; }
        catch (ClassCastException expected) { return expected.getClass().getName(); }
    }
    private static void reset() { CastCounter.operand = 0; CastCounter.next = 0; }
    @SuppressWarnings({"rawtypes", "unchecked"})
    public static void main(java.lang.String[] args) {
        TypeOperationProbe p = new TypeOperationProbe();
        Object wrong = Integer.valueOf(42);
        System.out.println("init-before=" + CastCounter.initialized);
        System.out.println("null=" + (p.cast(null) == null) + ":" + p.is(null) + ":" + p.face(null));
        System.out.println("wrong-predicate=" + p.is(wrong) + ":" + p.face(wrong));
        reset();
        java.lang.String error = failure(() -> p.ordered(wrong));
        System.out.println("wrong-order=" + error + ":" + CastCounter.operand + ":" + CastCounter.next);
        reset();
        Object absent = p.ordered(null);
        System.out.println("null-order=" + (absent == null) + ":" + CastCounter.operand + ":" + CastCounter.next);
        System.out.println("init-after-checks=" + CastCounter.initialized);
        SourcePayload payload = new SourcePayload();
        System.out.println("active-init=" + CastCounter.initialized);
        System.out.println("source=" + (p.cast(payload) == payload) + ":" + p.is(payload) + ":" + p.face(payload));
        reset();
        Object ordered = p.ordered(payload);
        System.out.println("valid-order=" + (ordered == payload) + ":" + CastCounter.operand + ":" + CastCounter.next);
        reset();
        boolean guardNull = p.guarded(null);
        System.out.println("guard-null=" + guardNull + ":" + CastCounter.operand);
        reset();
        boolean guardWrong = p.guarded(wrong);
        System.out.println("guard-wrong=" + guardWrong + ":" + CastCounter.operand);
        reset();
        boolean guardSource = p.guarded(payload);
        System.out.println("guard-source=" + guardSource + ":" + CastCounter.operand);
        Class<?> key = SourcePayload.class;
        System.out.println("map-null=" + (p.converter(key) == null));
        java.util.Map arranged = p.raw();
        arranged.put(key, payload);
        System.out.println("map-source=" + (p.converter(key) == payload));
        arranged.put(key, wrong);
        System.out.println("map-wrong=" + failure(() -> p.converter(key)));
        java.lang.String text = "literal";
        String shadow = new String();
        System.out.println("shadow=" + (p.shadow(shadow) == shadow) + ":" + (p.jdk(text) == text));
        System.out.println("shadow-wrong=" + failure(() -> p.shadow(text)) + ":" + failure(() -> p.jdk(shadow)));
        System.out.println("identity=" + (p.identity(wrong) == wrong) + ":" + (p.identity(payload) == payload) + ":" + (p.identity(null) == null));
        System.out.println("class=" + (p.type(key) == key) + ":" + (p.saved() == key) + ":" + failure(() -> p.type(wrong)) + ":" + (p.saved() == key));
    }
}
