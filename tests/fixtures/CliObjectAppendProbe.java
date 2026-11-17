import java.util.*;

public class CliObjectAppendProbe {
    static int calls;
    static int effects;
    static StringBuilder active;
    static class OptionGroupView {
        public String toString(){ calls++; return "group"; }
    }
    static class ReentrantView {
        public String toString(){ calls++; active.append("inside"); return "outside"; }
    }
    static class ThrowingView {
        public String toString(){ calls++; active.append("before"); throw new IllegalStateException(); }
    }
    static StringBuilder missing(){effects=effects*10+1;return null;}
    static Object argument(){effects=effects*10+2;return new OptionGroupView();}
    static String render(List<?> values){
        StringBuilder out=new StringBuilder();
        Iterator<?> cursor=values.iterator();
        while(cursor.hasNext()){out.append(cursor.next());}
        return out.toString();
    }
    public static int run(){
        calls=0;
        List<Object> values=new ArrayList<Object>();
        values.add(null);values.add("text");values.add(new OptionGroupView());
        if(!"nulltextgroup".equals(render(values))||calls!=1)return 1;
        active=new StringBuilder();
        List<Object> reentry=new ArrayList<Object>();reentry.add(new ReentrantView());
        Iterator<?> cursor=reentry.iterator();active.append(cursor.next());
        if(!"insideoutside".equals(active.toString())||calls!=2)return 2;
        active=new StringBuilder();
        List<Object> throwing=new ArrayList<Object>();throwing.add(new ThrowingView());
        Iterator<?> failure=throwing.iterator();
        try{active.append(failure.next());return 3;}catch(IllegalStateException expected){}
        if(!"before".equals(active.toString())||calls!=3)return 4;
        effects=0;
        try{missing().append(argument());return 5;}catch(NullPointerException expected){}
        if(effects!=12||calls!=3)return 6;
        return 0;
    }
    public static void main(String[] args){int observed=run();if(observed!=0)throw new AssertionError(observed);System.out.println(0);}
}
