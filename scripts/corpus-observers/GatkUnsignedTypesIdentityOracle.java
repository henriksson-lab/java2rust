import org.broadinstitute.hellbender.utils.UnsignedTypeUtil;

public final class GatkUnsignedTypesIdentityOracle {
    public static void main(String[] args) {
        Object first = new UnsignedTypeUtil();
        Object alias = first;
        Object second = new UnsignedTypeUtil();
        System.out.println("alias=" + first.equals(alias));
        System.out.println("distinct=" + !first.equals(second));
        System.out.println("class=" + first.getClass().getName());
        System.out.println("hash=" + (first.hashCode() == System.identityHashCode(first)));
        System.out.println("display=" + first.toString().equals(
                first.getClass().getName() + "@" + Integer.toHexString(first.hashCode())));
    }
}
