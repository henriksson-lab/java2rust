public class InheritedManagedFactoryOracle {
    public static void main(String[] args) {
        int actual=InheritedManagedFactoryProbe.run();
        if(actual!=0)throw new AssertionError("inherited factory case "+actual);
        System.out.println(actual);
    }
}
