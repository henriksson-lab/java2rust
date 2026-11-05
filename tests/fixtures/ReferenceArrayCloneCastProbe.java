public class ReferenceArrayCloneCastProbe {
    static String[] synchronizedSource;
    public static int run() {
        String originalValue = new String("one");
        String[] original = new String[]{originalValue, null};
        Object[] view = original;
        Object[] copied = view.clone();
        Object erased = copied;
        String[] recovered = (String[]) erased;
        if (recovered == original || recovered[0] != originalValue || recovered[1] != null) return 1;
        if (!erased.getClass().getName().equals("[Ljava.lang.String;")) return 2;
        recovered[0] = "changed";
        if (original[0] != originalValue) return 3;
        try { Integer[] wrong = (Integer[]) erased; return 4; } catch (ClassCastException expected) { }
        Object[] absent = null;
        try { absent.clone(); return 5; } catch (NullPointerException expected) { }
        synchronizedSource = new String[]{new String("sync"), null};
        Object[] sharedView = synchronizedSource;
        Object erasedSync = sharedView.clone();
        String[] recoveredSync = (String[]) erasedSync;
        if (recoveredSync == synchronizedSource || recoveredSync[0] != synchronizedSource[0] || recoveredSync[1] != null) return 6;
        recoveredSync[0] = "changed";
        if (!synchronizedSource[0].equals("sync")) return 7;
        if (!erasedSync.getClass().getName().equals("[Ljava.lang.String;")) return 8;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
