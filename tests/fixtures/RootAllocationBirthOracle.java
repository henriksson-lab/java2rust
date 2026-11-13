
public class RootAllocationBirthOracle {
    public static void main(String[] args) {
        if (RootAllocationBirthProbe.run(false) != 3 || RootAllocationBirthProbe.run(true) != 2) throw new AssertionError("nullable root alias");
        if (RootAllocationBirthProbe.nonnullable() != 2) throw new AssertionError("nonnull root");
        if (RootAllocationBirthProbe.rawChild(false).get() != 5 || RootAllocationBirthProbe.rawChild(true) != null) throw new AssertionError("raw subclass/null");
        if (RootAllocationBirthProbe.optionalRoot(false).isPresent() || RootAllocationBirthProbe.optionalRoot(true) != null) throw new AssertionError("native Optional");
        System.out.println(0);
    }
}
