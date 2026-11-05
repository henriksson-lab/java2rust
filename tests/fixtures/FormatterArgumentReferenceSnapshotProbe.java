public class FormatterArgumentReferenceSnapshotProbe {
    static int trace;
    static int reads;
    static int laterCalls;
    static void reset() { trace = 0; reads = 0; laterCalls = 0; }
    static int index() { reads++; trace = trace * 10 + 1; return 0; }
    static Object read(Object[] cells) { return cells[index()]; }
    static java.lang.String later(Object[] cells, StringBuilder old, boolean fail) {
        laterCalls++; trace = trace * 10 + 2;
        old.append("!");
        cells[0] = new StringBuilder("new");
        if (fail) throw new IllegalStateException("later");
        return "tail";
    }
    static void checked(boolean value, java.lang.String label) {
        if (!value) throw new AssertionError(label);
    }
    public static void main(java.lang.String[] args) {
        StringBuilder old = new StringBuilder("old");
        Object[] cells = {old};
        reset();
        java.lang.String formatted = java.lang.String.format("%1$s|%2$s|%<s|%1$s", cells[index()], later(cells, old, false));
        checked(formatted.equals("old!|tail|tail|old!") && old.toString().equals("old!")
            && cells[0] != old && trace == 12 && reads == 1 && laterCalls == 1, "indexed varargs capture");
        System.out.println("indexed:" + formatted + "|trace=" + trace + "|reads=" + reads + "|later=" + laterCalls);
        // This is a separate ARRAY-overload invocation after replacement. It
        // observes the current cell; it does not prove per-directive reentry.
        java.lang.String arrayNow = java.lang.String.format("%1$s|%1$s", cells);
        checked(arrayNow.equals("new|new"), "array overload current cell");
        System.out.println("array-after:" + arrayNow);

        StringBuilder getterOld = new StringBuilder("getter");
        Object[] getterCells = {getterOld};
        reset();
        java.lang.String fromGetter = java.lang.String.format("%1$s|%2$s|%1$s", read(getterCells), later(getterCells, getterOld, false));
        checked(fromGetter.equals("getter!|tail|getter!") && getterCells[0] != getterOld
            && trace == 12 && reads == 1 && laterCalls == 1, "getter varargs capture");
        System.out.println("getter:" + fromGetter + "|trace=" + trace + "|reads=" + reads + "|later=" + laterCalls);

        StringBuilder nullTemplateOld = new StringBuilder("null-template");
        Object[] nullTemplateCells = {nullTemplateOld};
        reset();
        boolean nullTemplate = false;
        try { java.lang.String.format((java.lang.String)null, nullTemplateCells[index()], later(nullTemplateCells, nullTemplateOld, false)); }
        catch (NullPointerException expected) { nullTemplate = true; }
        checked(nullTemplate && nullTemplateOld.toString().equals("null-template!") && nullTemplateCells[0] != nullTemplateOld
            && trace == 12 && reads == 1 && laterCalls == 1, "template checked after argument values");
        System.out.println("null-template:" + nullTemplate + "|trace=" + trace);

        StringBuilder throwingOld = new StringBuilder("throw");
        Object[] throwingCells = {throwingOld};
        reset();
        boolean throwingValue = false;
        try { java.lang.String.format((java.lang.String)null, throwingCells[index()], later(throwingCells, throwingOld, true)); }
        catch (IllegalStateException expected) { throwingValue = true; }
        checked(throwingValue && throwingOld.toString().equals("throw!") && throwingCells[0] != throwingOld
            && trace == 12 && reads == 1 && laterCalls == 1, "throwing value precedes null template");
        System.out.println("throwing-value:" + throwingValue + "|trace=" + trace);
    }
}
