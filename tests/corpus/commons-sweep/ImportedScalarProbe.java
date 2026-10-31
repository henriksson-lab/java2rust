package sweep.imports;

import static sweep.imports.ImportedValues.CR;
import static sweep.imports.ImportedValues.EMPTY;

class ImportedValues {
    static final char CR = '\r';
    static final String EMPTY = "";
}

public class ImportedScalarProbe {
    static int code() { return CR; }
    static int classify(int value) {
        switch (value) {
            case CR: return 1;
            default: return 0;
        }
    }
    static int text() {
        CharSequence value = "before";
        value = EMPTY;
        return value.length();
    }
    public static int run() {
        if (code() != 13 || classify(13) != 1 || classify(10) != 0) return 1;
        if (text() != 0) return 2;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
