public class ConstructionPhaseViewProbe {
    static int trace;
    static Parent saved;
    static int virtualDefault;
    static int mark(int digit) { trace=trace*10+digit; return digit; }
    static class Parent {
        static { mark(1); }
        int observed=read();
        Parent(){ mark(3); saved=this; virtualDefault=read(); }
        int read(){ return -1; }
    }
    static class Child extends Parent {
        static { mark(2); }
        int value=mark(4);
        { value=9; mark(5); }
        Child(){ super(); mark(6); }
        int read(){return value;}
    }
    static class Delegating {
        static { mark(7); }
        int value=mark(8);
        Delegating(){this(0);mark(0);}
        Delegating(int ignored){mark(9);}
    }
    public static int run(){
        Child child=new Child();
        if(trace!=123456||child.observed!=0||virtualDefault!=0||saved.read()!=9||child.read()!=9)return 1;
        child.value=11;
        if(saved.read()!=11)return 2;
        trace=0;
        Child again=new Child();
        if(trace!=3456||again.observed!=0||saved.read()!=9)return 3;
        trace=0;
        Delegating first=new Delegating();
        if(trace!=7890||first.value!=8)return 4;
        trace=0;
        Delegating second=new Delegating();
        if(trace!=890||second.value!=8)return 5;
        return 0;
    }
    public static void main(String[] args){System.out.println(run());}
}
