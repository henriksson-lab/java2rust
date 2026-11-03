public class AnonymousStaticAliasProbe {
    interface Read {int get(int call_count);}
    public static void main(String[] args){
        Read reader=AliasOwner.make();
        if(reader.get(7)!=7||AliasOwner.count()!=1)throw new AssertionError(1);
        System.out.println("0");
    }
}
class AliasOwner {
    static int CallCount;
    static int count(){return CallCount;}
    static AnonymousStaticAliasProbe.Read make(){return new AnonymousStaticAliasProbe.Read(){
        public int get(int call_count){CallCount++;return call_count;}
    };}
}
