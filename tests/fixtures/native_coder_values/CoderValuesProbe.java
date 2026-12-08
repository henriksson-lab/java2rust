import java.nio.BufferOverflowException;
import java.nio.BufferUnderflowException;
import java.nio.charset.*;

public class CoderValuesProbe {
    static void require(boolean value) { if (!value) throw new Error("coder value contract"); }
    static CoderResult pass(CoderResult value) { return value; }
    static CodingErrorAction passAction(CodingErrorAction value) { return value; }
    static class Holder {
        CoderResult result;
        CodingErrorAction action;
        Holder(CoderResult result, CodingErrorAction action) { this.result = result; this.action = action; }
        CoderResult get() { return result; }
    }
    static void cause(Exception error) {
        require(error.getCause() == null);
        Exception original = new Exception("coder cause");
        require(error.initCause(original) == error && error.getCause() == original);
        try { error.initCause(null); throw new Error("cause reopened"); }
        catch (IllegalStateException closed) { require(closed.getCause() == error && error.getCause() == original); }
    }
    static void thrown(CoderResult value, String className, int inputLength) throws Exception {
        try { value.throwException(); throw new Error("missing coder exception"); }
        catch (Exception error) {
            require(className.equals(error.getClass().getName()));
            if (error instanceof MalformedInputException) {
                require(((MalformedInputException) error).getInputLength() == inputLength);
                require(("Input length = " + inputLength).equals(error.getMessage()));
            } else if (error instanceof UnmappableCharacterException) {
                require(((UnmappableCharacterException) error).getInputLength() == inputLength);
                require(("Input length = " + inputLength).equals(error.getMessage()));
            } else { require(error.getMessage() == null); }
            cause(error);
        }
    }
    static void result(CoderResult value, CoderResult again, int kind, int length) throws Exception {
        require(value.isUnderflow() == (kind == 0) && value.isOverflow() == (kind == 1));
        require(value.isError() == (kind >= 2));
        require(value.isMalformed() == (kind == 2) && value.isUnmappable() == (kind == 3));
        require(pass(value) == value && value == again && value.equals(again));
        require(value.hashCode() == again.hashCode());
        Object erased = value;
        require(erased == value && erased instanceof CoderResult && ((CoderResult) erased) == value);
        require(value.getClass() == CoderResult.class && "java.nio.charset.CoderResult".equals(value.getClass().getName()));
        Holder holder = new Holder(value, CodingErrorAction.REPORT);
        require(holder.get() == value && holder.action == CodingErrorAction.REPORT);
        if (kind < 2) {
            String literal = kind == 0 ? "UNDERFLOW" : "OVERFLOW";
            require(value.toString() == literal && value.toString() == value.toString());
            try { value.length(); throw new Error("missing nonerror length failure"); }
            catch (UnsupportedOperationException error) { require(error.getMessage() == null); cause(error); }
            thrown(value, kind == 0 ? "java.nio.BufferUnderflowException" : "java.nio.BufferOverflowException", 0);
        } else {
            require(value.length() == length);
            String expected = (kind == 2 ? "MALFORMED[" : "UNMAPPABLE[") + length + "]";
            String first = value.toString(), second = value.toString();
            require(expected.equals(first) && first.equals(second) && first != second);
            thrown(value, kind == 2 ? "java.nio.charset.MalformedInputException" : "java.nio.charset.UnmappableCharacterException", length);
        }
    }
    static void action(CodingErrorAction value, String literal) {
        Object erased = value;
        require(passAction(value) == value && erased == value && ((CodingErrorAction) erased) == value);
        require(erased instanceof CodingErrorAction && value.equals(erased));
        require(value.hashCode() == erased.hashCode());
        require(value.toString() == literal && value.toString() == value.toString());
        require(value.getClass() == CodingErrorAction.class && "java.nio.charset.CodingErrorAction".equals(value.getClass().getName()));
    }
    public static int run() throws Exception {
        result(CoderResult.UNDERFLOW, CoderResult.UNDERFLOW, 0, 0);
        result(CoderResult.OVERFLOW, CoderResult.OVERFLOW, 1, 0);
        for (int length : new int[]{1, 2, 4, 5, 16, Integer.MAX_VALUE}) {
            CoderResult malformed = CoderResult.malformedForLength(length), unmappable = CoderResult.unmappableForLength(length);
            result(malformed, CoderResult.malformedForLength(length), 2, length);
            result(unmappable, CoderResult.unmappableForLength(length), 3, length);
            require(malformed != unmappable && !malformed.equals(unmappable));
        }
        for (int length : new int[]{Integer.MIN_VALUE, -1, 0}) {
            try { CoderResult.malformedForLength(length); throw new Error("invalid malformed length"); }
            catch (IllegalArgumentException error) { require("Non-positive length".equals(error.getMessage())); cause(error); }
            try { CoderResult.unmappableForLength(length); throw new Error("invalid unmappable length"); }
            catch (IllegalArgumentException error) { require("Non-positive length".equals(error.getMessage())); cause(error); }
        }
        require(CoderResult.malformedForLength(1).toString() != "MALFORMED[1]");
        action(CodingErrorAction.REPORT, "REPORT"); action(CodingErrorAction.REPLACE, "REPLACE"); action(CodingErrorAction.IGNORE, "IGNORE");
        require(CodingErrorAction.REPORT != CodingErrorAction.REPLACE && CodingErrorAction.REPORT != CodingErrorAction.IGNORE
            && CodingErrorAction.REPLACE != CodingErrorAction.IGNORE);
        require(!CoderResult.UNDERFLOW.equals(CodingErrorAction.REPORT));
        CoderResult missing = null; CodingErrorAction missingAction = null;
        require(missing == null && missingAction == null && !(missing instanceof CoderResult));
        try { missing.isError(); throw new Error("missing null result failure"); }
        catch (NullPointerException expected) { require(expected.getCause() == null); }
        try { missing.throwException(); throw new Error("missing null throw failure"); }
        catch (NullPointerException expected) { require(expected.getCause() == null); }
        try { missingAction.toString(); throw new Error("missing null action failure"); }
        catch (NullPointerException expected) { require(expected.getCause() == null); }
        Object actionObject = CodingErrorAction.REPORT;
        try { CoderResult wrong = (CoderResult) actionObject; throw new Error("wrong coder cast accepted"); }
        catch (ClassCastException expected) { require(expected.getCause() == null); }
        try { CoderResult.malformedForLength(1).throwException(); throw new Error("missing close-null exception"); }
        catch (MalformedInputException closedNull) {
            require(closedNull.initCause(null) == closedNull && closedNull.getCause() == null);
            try { closedNull.initCause(new Exception("coder cause")); throw new Error("initialized null reopened"); }
            catch (IllegalStateException error) { require(error.getCause() == closedNull && closedNull.getCause() == null); }
        }
        return 0;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
