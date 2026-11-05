public class AssignmentResultHeaderProbe {
    interface Op { int apply(int value); }
    static Op callback;
    static int receiverCalls;

    static Op bare(Op next) { return callback = next; }
    static Op qualified(Op next) { return AssignmentResultHeaderProbe.callback = next; }
    static AssignmentResultHeaderProbe receiver() { receiverCalls++; return null; }
    static Op throughValue(Op next) { return receiver().callback = next; }
    static Op nullable(Op next) { return callback = next; }
    static Op parameterShadow(Op callback, Op next) { return callback = next; }
    static Op localShadow(Op first, Op next) { Op callback = first; return callback = next; }
    static Op localNullableStore(Op next) { Op value = null; return value = next; }

    enum Slot {
        ONE;
        Op value;
        Op bare(Op next) { return value = next; }
        Op explicit(Op next) { return this.value = next; }
        Op nullable(Op next) { return value = next; }
    }

    static void check(String label, boolean value) {
        if (!value) { throw new AssertionError(label); }
        System.out.println(label + ":true");
    }
    public static void main(String[] args) {
        Op first = x -> x + 1;
        Op second = x -> x + 2;
        Op returned = bare(first);
        check("bare", returned == first && callback == first && returned.apply(3) == 4);
        returned = qualified(second);
        check("qualified", returned == second && callback == second);
        returned = throughValue(first);
        check("value", receiverCalls == 1 && returned == first && callback == first);
        returned = Slot.ONE.bare(first);
        check("enum-bare", returned == first && Slot.ONE.value == first);
        returned = Slot.ONE.explicit(second);
        check("enum-explicit", returned == second && Slot.ONE.value == second);
        returned = localNullableStore(second);
        check("local-null-store", returned == second);
        callback = first;
        returned = parameterShadow(first, second);
        check("parameter-shadow", returned == second && callback == first);
        returned = localShadow(first, second);
        check("local-shadow", returned == second && callback == first);
        Op present = nullable(second);
        Op absent = nullable(null);
        check("nullable", present == second && absent == null && callback == null);
        Op enumPresent = Slot.ONE.nullable(first);
        Op enumAbsent = Slot.ONE.nullable(null);
        check("enum-nullable", enumPresent == first && enumAbsent == null && Slot.ONE.value == null);
    }
}
