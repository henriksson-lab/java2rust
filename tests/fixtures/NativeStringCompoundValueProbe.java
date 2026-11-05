public class NativeStringCompoundValueProbe {
    static class String {}
    static class Holder {java.lang.String text; Holder(java.lang.String text){this.text=text;}}
    static Holder current;
    static java.lang.String suffix, retained;
    static int receiverCalls, rhsCalls, argumentCalls;
    static boolean sawStored;
    static Holder owner(){receiverCalls++;return current;}
    static java.lang.String rhs(){rhsCalls++;return suffix;}
    static java.lang.String returned(){return owner().text+=rhs();}
    static java.lang.String observe(java.lang.String value){
        argumentCalls++;
        sawStored=value==current.text;
        retained=value;
        current.text=new java.lang.String("replacement");
        return value;
    }
    static void reset(java.lang.String initial,java.lang.String right){current=new Holder(initial);suffix=right;retained=null;receiverCalls=0;rhsCalls=0;argumentCalls=0;sawStored=false;}
    static void row(java.lang.String name,boolean pass){System.out.println(name+":"+pass);if(!pass)throw new AssertionError(name);}
    static java.lang.String throwingRhs(){rhsCalls++;throw new IllegalStateException("rhs");}
    public static void main(java.lang.String[] args){
        reset(new java.lang.String("old"),new java.lang.String("!"));
        java.lang.String old=current.text;
        java.lang.String result=(owner().text+=rhs());
        row("stored-value-same-header",result==current.text && result!=old && result.equals("old!") && old.equals("old") && receiverCalls==1 && rhsCalls==1);
        reset(null,null);
        result=(owner().text+=rhs());
        row("null-operands-owned-value",result!=null && result==current.text && result.equals("nullnull") && receiverCalls==1 && rhsCalls==1);
        reset(new java.lang.String("old"),new java.lang.String("!"));
        result=observe(owner().text+=rhs());
        row("argument-escape-stored-first",sawStored && result==retained && result!=current.text && result.equals("old!") && current.text.equals("replacement") && receiverCalls==1 && rhsCalls==1 && argumentCalls==1);
        reset(new java.lang.String("return"),new java.lang.String("!"));
        result=returned();
        row("return-escape-same-header",result==current.text && result.equals("return!") && receiverCalls==1 && rhsCalls==1);
        java.lang.String local=new java.lang.String("local");
        java.lang.String oldLocal=local;
        local+=local;
        row("local-old-read-retained",local.equals("locallocal") && oldLocal.equals("local") && local!=oldLocal);
        java.lang.String stable=new java.lang.String("stable");
        java.lang.String stableAlias=stable;
        rhsCalls=0;
        boolean caught=false;
        try {stable+=throwingRhs();} catch(IllegalStateException expected){caught=true;}
        row("local-throw-keeps-header",caught && rhsCalls==1 && stable==stableAlias && stable.equals("stable") && stableAlias.equals("stable"));
    }
}
