public class SystemIdentityOperationsProbe {
    static Key saved;
    static int calls;
    static int hashCalls;
    static class Key {
        int value;
        @Override public int hashCode(){hashCalls++;return 17;}
    }
    static class System {
        static int identityHashCode(int value){return value+40;}
    }
    static Key next(){calls++;return saved;}
    static int java_system_identity_hash_code(Key ignored){throw new AssertionError("source helper trap");}
    public static int run(){
        if(java.lang.System.identityHashCode(null)!=0)return 1;
        Key value=new Key();saved=value;
        int first=java.lang.System.identityHashCode(next());
        int second=java.lang.System.identityHashCode(next());
        if(first!=second||calls!=2||hashCalls!=0)return 2;
        if(System.identityHashCode(2)!=42)return 3;
        if(value.hashCode()!=17||hashCalls!=1)return 4;
        if(java.lang.System.identityHashCode(value)!=first||hashCalls!=1)return 5;
        return 0;
    }
    public static void main(String[] args){java.lang.System.out.println(run());}
}
