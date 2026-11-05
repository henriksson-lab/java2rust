public class NativeBoxedCompoundProbe {
    static int rhsCalls;
    static int sideEffect(){rhsCalls++;return 1;}
    static int throwingRhs(){rhsCalls++;throw new IllegalStateException("rhs");}
    static void row(java.lang.String name,boolean pass){System.out.println(name+":"+pass);if(!pass)throw new AssertionError(name);}
    public static void main(java.lang.String[] args){
        java.lang.Integer n=1;
        java.lang.Integer old=n;
        java.lang.Integer result=(n+=1);
        row("cached-rebox-store-value",result==n && result==java.lang.Integer.valueOf(2) && old==java.lang.Integer.valueOf(1) && old.intValue()==1);
        n=1000;
        old=n;
        result=(n+=1);
        row("changed-value-old-immutable",result==n && result.intValue()==1001 && old.intValue()==1000 && result!=old);
        n=null;
        rhsCalls=0;
        boolean caught=false;
        try {n+=sideEffect();} catch(NullPointerException expected){caught=true;}
        row("null-unbox-before-rhs",caught && rhsCalls==0 && n==null);
        n=java.lang.Integer.valueOf(3);
        old=n;
        rhsCalls=0;
        caught=false;
        try {n+=throwingRhs();} catch(IllegalStateException expected){caught=true;}
        row("throw-keeps-old-header",caught && rhsCalls==1 && n==old && n.intValue()==3 && old.intValue()==3);
    }
}
