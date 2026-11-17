import java.util.*;

public class CliObjectQueryProbe {
    static final class Group {
        int state;
        Group(int state) { this.state=state; }
    }
    static final class Query {
        static final RuntimeException MARKER=new RuntimeException("query-marker");
        final int wanted;
        final boolean throwing;
        int calls;
        String seen="";
        Query(int wanted,boolean throwing) { this.wanted=wanted; this.throwing=throwing; }
        @Override public boolean equals(Object other) {
            calls++;
            if(throwing)throw MARKER;
            if(other==this)return false;
            if(other==null) { seen+="N"; return false; }
            if(other instanceof Group) { seen+="G"; return ((Group)other).state==wanted; }
            seen+="S";
            return false;
        }
        void reset() { calls=0; seen=""; }
    }
    static List<Object> shared;
    static int effects;
    static List<Object> receiver() { effects=effects*10+1; return shared; }
    static Object query() { effects=effects*10+2; return new String("x"); }
    @SuppressWarnings("rawtypes") static List raw(List<?> values) { return values; }
    static List<?> wildcard(List<Object> values) { return Collections.unmodifiableList(values); }

    @SuppressWarnings({"rawtypes","unchecked"}) public static int run() {
        Group group=new Group(1);
        Group alias=group;
        Group remaining=new Group(7);
        List<Object> required=new ArrayList<>();
        required.add(new String("alpha")); required.add(group); required.add(null); required.add(remaining);
        if(!required.contains(new String("alpha"))||required.contains(new Group(1)))return 1;
        if(!required.remove(new String("alpha"))||!required.remove(alias))return 2;
        alias.state=19;
        if(group.state!=19||!required.contains(null)||!required.remove((Object)null))return 3;
        if(required.size()!=1||required.contains("missing"))return 4;
        List copy=new ArrayList(raw(wildcard(required)));
        if(!copy.remove(remaining)||!copy.isEmpty()||required.size()!=1)return 5;
        if(!raw(wildcard(required)).contains(remaining))return 6;

        List<Object> duplicates=new ArrayList<>();
        String first=new String("duplicate"); String second=new String("duplicate");
        duplicates.add(first); duplicates.add(second);
        if(!duplicates.remove(new String("duplicate"))||duplicates.size()!=1||duplicates.get(0)!=second)return 7;

        List<Object> observed=new ArrayList<>();
        observed.add("other"); observed.add(null); observed.add(remaining);
        Query selected=new Query(7,false);
        if(!observed.contains(selected)||selected.calls!=3||!selected.seen.equals("SNG"))return 8;
        selected.reset();
        if(!observed.remove(selected)||selected.calls!=3||!selected.seen.equals("SNG")||observed.size()!=2)return 9;
        List<Object> self=new ArrayList<>(); self.add(selected); selected.reset();
        if(self.contains(selected)||selected.calls!=1)return 10;
        selected.reset(); if(self.remove(selected)||selected.calls!=1||self.size()!=1)return 11;
        Query failure=new Query(0,true);
        try { observed.contains(failure); return 12; }
        catch(RuntimeException error) { if(error!=Query.MARKER)return 13; }
        if(failure.calls!=1||observed.size()!=2)return 14;
        failure.reset();
        try { observed.remove(failure); return 15; }
        catch(RuntimeException error) { if(error!=Query.MARKER)return 16; }
        if(failure.calls!=1||observed.size()!=2)return 17;

        List<Object> indexed=new ArrayList<>();
        indexed.add(Integer.valueOf(0)); indexed.add("keep");
        if(!indexed.remove((Object)Integer.valueOf(0))||indexed.size()!=1)return 18;
        Object at=indexed.remove(0);
        if(!"keep".equals(at)||!indexed.isEmpty())return 19;

        List<Object> fixed=Arrays.asList((Object)"fixed");
        if(fixed.remove("absent"))return 20;
        try { fixed.remove("fixed"); return 21; } catch(UnsupportedOperationException expected) {}
        List<Object> readonly=Collections.unmodifiableList(required);
        failure.reset();
        try { readonly.remove(failure); return 22; } catch(UnsupportedOperationException expected) {}
        if(failure.calls!=0)return 23;

        shared=new ArrayList<>(); shared.add("x"); effects=0;
        if(!receiver().contains(query())||effects!=12)return 24;
        shared=null; effects=0;
        try { receiver().contains(query()); return 25; } catch(NullPointerException expected) {}
        if(effects!=12)return 26;
        return 0;
    }
    public static void main(String[] args) {
        int observed=run();
        if(observed!=0)throw new AssertionError(observed);
        System.out.println(0);
    }
}
