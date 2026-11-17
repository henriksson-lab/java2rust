import java.util.*;

public class ThrowingCollectionPolicyProbe {
    static final RuntimeException RECEIVER_MARKER=new RuntimeException("receiver-marker");
    static final RuntimeException ARGUMENT_MARKER=new RuntimeException("argument-marker");
    static int effects;
    static final List<Object> backing=new ArrayList<>();
    static final class Token { int value; Token(int value){this.value=value;} }
    static List<Object> nullValues(){effects=effects*10+1;return null;}
    static List<Object> receiverValues(){effects=effects*10+1;return backing;}
    static List<Object> wrap(List<Object> values){return Collections.unmodifiableList(values);}
    static List<Object> throwingReceiver(){effects=effects*10+1;throw RECEIVER_MARKER;}
    static Object argument(){effects=effects*10+2;return "query";}
    static Object throwingArgument(){effects=effects*10+2;throw ARGUMENT_MARKER;}

    public static int run(){
        Token live=new Token(3); Token alias=live;
        List<Token> readonly=Collections.unmodifiableList(new ArrayList<Token>());
        try {readonly.remove(live);return 1;}catch(UnsupportedOperationException expected){}
        live.value=17;
        if(alias!=live||alias.value!=17)return 2;

        effects=0;
        try {Collections.unmodifiableList(nullValues()).remove(argument());return 3;}
        catch(NullPointerException expected){}
        if(effects!=1)return 4;

        backing.clear();backing.add("keep");effects=0;
        try {Collections.unmodifiableList(receiverValues()).remove(argument());return 5;}
        catch(UnsupportedOperationException expected){}
        if(effects!=12||backing.size()!=1)return 6;

        effects=0;
        try {Collections.unmodifiableList(throwingReceiver()).remove(argument());return 7;}
        catch(RuntimeException error){if(error!=RECEIVER_MARKER)return 8;}
        if(effects!=1)return 9;

        effects=0;
        try {Collections.unmodifiableList(receiverValues()).remove(throwingArgument());return 10;}
        catch(RuntimeException error){if(error!=ARGUMENT_MARKER)return 11;}
        if(effects!=12||backing.size()!=1)return 12;

        effects=0;
        try {Collections.unmodifiableList(receiverValues()).clear();return 13;}
        catch(UnsupportedOperationException expected){}
        if(effects!=1||backing.size()!=1)return 14;

        effects=0;
        try {wrap(nullValues());return 15;}
        catch(NullPointerException expected){}
        if(effects!=1)return 16;
        return 0;
    }
    public static void main(String[] args){
        int observed=run();
        if(observed!=0)throw new AssertionError(observed);
        System.out.println(0);
    }
}
