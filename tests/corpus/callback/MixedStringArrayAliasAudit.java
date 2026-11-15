package arrayaliases;

import java.util.ArrayList;
import java.util.List;

public class MixedStringArrayAliasAudit {
    private static final String[] INTRINSIC_EMPTY = new String[0];
    private static final java.lang.String[] QUALIFIED_EMPTY = new java.lang.String[0];

    static String[] fromQualified(List<java.lang.String> values) {
        return values.toArray(INTRINSIC_EMPTY);
    }

    static java.lang.String[] fromIntrinsic(List<String> values) {
        return values.toArray(QUALIFIED_EMPTY);
    }

    static String[] intoQualified(List<java.lang.String> values, String[] destination) {
        return values.toArray(destination);
    }

    public static int run() {
        List<String> intrinsic = new ArrayList<>();
        List<java.lang.String> qualified = new ArrayList<>();
        if (fromIntrinsic(intrinsic) != QUALIFIED_EMPTY) return 1;
        if (fromQualified(qualified) != INTRINSIC_EMPTY) return 2;
        String marker = new String(new char[] {'x'});
        qualified.add(marker);
        qualified.add(null);
        String[] result = fromQualified(qualified);
        if (result == INTRINSIC_EMPTY || result.length != 2 || result[0] != marker || result[1] != null) return 3;
        result[0] = null;
        if (qualified.get(0) != marker) return 4;
        intrinsic.add(marker);
        java.lang.String[] other = fromIntrinsic(intrinsic);
        if (other.length != 1 || other[0] != marker) return 5;
        String[] longer = new String[] {marker, marker, marker};
        String[] reused = intoQualified(qualified, longer);
        if (reused != longer || longer[0] != marker || longer[1] != null || longer[2] != null) return 6;
        return 0;
    }

    public static void main(String[] args) {
        System.out.println(run());
    }
}
