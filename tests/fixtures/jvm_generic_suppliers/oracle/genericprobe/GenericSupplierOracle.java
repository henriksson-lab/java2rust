package genericprobe;
public class GenericSupplierOracle {
    public static void main(String[] args) {
        System.out.println("emptyCreated=" + (GenericProbe.empty() != null) + ":" + GenericProbe.calls);
        System.out.println("absent=" + (GenericProbe.absent() == null) + ":" + GenericProbe.calls);
        System.out.println("bounded=" + (GenericProbe.boundedAbsent() == null));
        System.out.println("value=" + GenericProbe.value());
        System.out.println("nullSupplier=" + (GenericProbe.choose(null) == null));
        System.out.println("countedFirst=" + (GenericProbe.countedAbsent() == null) + ":" + GenericProbe.calls);
        System.out.println("countedSecond=" + (GenericProbe.countedAbsent() == null) + ":" + GenericProbe.calls);
    }
}
