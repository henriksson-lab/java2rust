
            enum EnumPayloadLocation {
                FIRST(2), ALIAS(FIRST);
                interface Op {int apply(int x);}
                final Op fixed;
                Op callback;
                int count;
                static int events;
                EnumPayloadLocation(int count) {
                    this.fixed=x->x+count; this.callback=fixed; this.count=count;
                }
                EnumPayloadLocation(EnumPayloadLocation alias) {
                    this.fixed=alias.fixed; this.callback=alias.callback; this.count=alias.count;
                }
                int plain(int n){return this.count=n;}
                int compound(int n){return this.count+=n;}
                int bare(int n){return count+=n;}
                Op assignCallback(Op next){return this.callback=next;}
                int shadow(int count){count+=1;return count;}
                static int staticWrite(int n){return events=n;}
                static int effect(){events++;return events;}
                static int plainOther(EnumPayloadLocation receiver){return receiver.count=effect();}
                static int compoundOther(EnumPayloadLocation receiver){return receiver.count+=effect();}
                static int invokePlainNull(){return plainOther(null);}
                static int invokeCompoundNull(){return compoundOther(null);}
            }
        
public class RequiredEnumAssignmentProbe {
    static void check(String label, boolean value) {
        if (!value) { throw new AssertionError(label); }
        System.out.println(label + ":true");
    }
    public static void main(String[] args) {
        EnumPayloadLocation.Op next = x -> x * 2;
        EnumPayloadLocation.Op result = EnumPayloadLocation.FIRST.assignCallback(next);
        check("required", result == next && EnumPayloadLocation.FIRST.callback == next
                && result.apply(4) == 8);
        check("fixed-alias", EnumPayloadLocation.FIRST.fixed == EnumPayloadLocation.ALIAS.fixed);
        EnumPayloadLocation.Op alias = EnumPayloadLocation.ALIAS.assignCallback(result);
        check("result-alias", alias == result && EnumPayloadLocation.ALIAS.callback == alias
                && EnumPayloadLocation.FIRST.callback == alias);
        check("original-fixed", EnumPayloadLocation.FIRST.fixed.apply(4) == 6
                && EnumPayloadLocation.ALIAS.fixed.apply(4) == 6);
    }
}
