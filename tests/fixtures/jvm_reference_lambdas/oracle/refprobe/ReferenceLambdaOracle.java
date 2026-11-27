package refprobe;
public class ReferenceLambdaOracle {
    public static void main(String[] args) {
        System.out.println("creation=" + (ReferenceProbe.NORMAL != null) + ":" + ReferenceProbe.calls);
        String unchanged = new String("kept");
        System.out.println("identity=" + (ReferenceProbe.invoke(unchanged) == unchanged) + ":" + ReferenceProbe.calls);
        System.out.println("trim=" + ReferenceProbe.invoke(" value ") + ":" + ReferenceProbe.calls);
        System.out.println("null=" + (ReferenceProbe.invoke(null) == null) + ":" + ReferenceProbe.calls);
        System.out.println("supplier=" + (ReferenceProbe.nullable() == null));
        System.out.println("named=" + ReferenceProbe.named());
        String identity = new String("identity");
        System.out.println("fieldIdentity=" + (ReferenceProbe.identity(identity) == identity));
        System.out.println("fieldIdentityNull=" + (ReferenceProbe.identity(null) == null));
        try { ReferenceProbe.fail("failure"); throw new AssertionError(); }
        catch (IllegalArgumentException error) { System.out.println("failure=" + error.getMessage() + ":" + ReferenceProbe.calls); }
    }
}
