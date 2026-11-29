package observer;
import library.Values;

public final class Main {
    public static int run() {
        Values values = new Values();
        if (Values.initializations != 0) return 1;
        if (values.getValues() != null) return 2;
        if (Values.initializations != 0) return 3;
        String original = new String("original");
        String replacement = new String("replacement");
        values.add(original);
        values.add(null);
        String[] first = values.getValues();
        if (Values.initializations != 1) return 4;
        if (first == null || first.length != 2) return 5;
        if (first[0] != original || first[1] != null) return 6;
        String[] second = values.getValues();
        if (first == second) return 7;
        if (second[0] != original || second[1] != null) return 8;
        if (Values.initializations != 1) return 9;
        first[0] = replacement;
        if (second[0] != original) return 10;
        values.set(0, replacement);
        if (second[0] != original) return 11;
        String[] third = values.getValues();
        if (third == first || third == second) return 12;
        if (third[0] != replacement || third[1] != null) return 13;
        if (first[0] != replacement || second[0] != original) return 14;
        if (Values.initializations != 1) return 15;
        Values empty = new Values();
        if (empty.getValues() != null) return 16;
        if (Values.initializations != 1) return 17;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
