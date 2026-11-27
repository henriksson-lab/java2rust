public class ConstructorArgumentOracle {
    public static void main(String[] args) {
        Object input = new Object();
        ConstructorTrace.marks=0; ConstructorTrace.stop=0;
        ConstructorProbe first = new ConstructorProbe(input);
        System.out.println("success-trace="+ConstructorTrace.marks);
        System.out.println("success-fields="+first.value+":"+first.initialized+":"+first.derived);
        System.out.println("success-alias="+(first.base==input)+":"+(first.own==input)+":"+(ConstructorTrace.escaped==first));
        ConstructorTrace.marks=0;
        ConstructorProbe second = new ConstructorProbe(11,input);
        System.out.println("fresh="+(first!=second)+":"+(second.base==input&&second.own==input)+":"+ConstructorTrace.marks+":"+second.value);
        RuntimeException failure = new IllegalStateException("retained"); ConstructorTrace.failure=failure;
        for(int stage:new int[]{1,2,3,4,8,5,9,6,7}) {
            ConstructorTrace.marks=0; ConstructorTrace.stop=stage; ConstructorTrace.escaped=null;
            try { new ConstructorProbe(input); throw new AssertionError("missing failure"); }
            catch(RuntimeException caught) {
                ConstructorProbe escaped=(ConstructorProbe)ConstructorTrace.escaped;
                String row="fail-"+stage+"="+(caught==failure)+":"+ConstructorTrace.marks+":"+(escaped!=null);
                if(escaped!=null) { row+=":"+escaped.value+":"+escaped.initialized+":"+escaped.derived+":"+(escaped.base==input)+":"+(escaped.own==null); }
                System.out.println(row);
            }
        }
    }
}
