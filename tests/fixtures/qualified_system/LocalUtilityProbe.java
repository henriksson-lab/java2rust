public class LocalUtilityProbe {
    public static int run(){
        if(java.lang.System.identityHashCode(null)!=0)return 1;
        {
            class java {static class lang {static class System {static int identityHashCode(Object ignored){return 42;}}}}
            if(java.lang.System.identityHashCode(null)!=42)return 2;
        }
        if(java.lang.System.identityHashCode(null)!=0)return 3;
        return 0;
    }
    public static void main(String[] args){if(run()!=0)throw new AssertionError();}
}
