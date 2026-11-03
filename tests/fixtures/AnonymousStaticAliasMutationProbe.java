public class AnonymousStaticAliasMutationProbe {
    interface Read {int get(int call_count);}
    public static void main(String[] args) {
        Read reader = MixedAliasOwner.make();
        if (reader.get(7) != 8028 || MixedAliasOwner.count() != 11) throw new AssertionError("field mutations");
        Object object = reader;
        if (!object.equals(null) || object.equals(object)) throw new AssertionError("exact reference parameter");
        if (MixedAliasOwner.count() != 11) throw new AssertionError("shadow changed field");
        System.out.println("0");
    }
}
class MixedAliasOwner {
    static int CallCount;
    static int count() {return CallCount;}
    static AnonymousStaticAliasMutationProbe.Read make() {
        return new AnonymousStaticAliasMutationProbe.Read() {
            public int get(int call_count) {
                int assigned = (CallCount = call_count);
                CallCount = assigned;
                CallCount += 2;
                int old = CallCount++;
                int now = ++CallCount;
                {int CallCount = 40; CallCount++; CallCount += 1; if (CallCount != 42) return -1;}
                return assigned * 1000 + old * 100 + now * 10 + CallCount + call_count;
            }
            public boolean equals(Object CallCount) {return CallCount == null;}
        };
    }
}
