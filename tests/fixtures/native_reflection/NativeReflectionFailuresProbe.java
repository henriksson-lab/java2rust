import java.lang.reflect.Constructor;
import java.lang.reflect.InvocationTargetException;

public class NativeReflectionFailuresProbe {
    private static final IllegalStateException INIT = new IllegalStateException("init");
    private static final AssertionError INIT_ERROR = new AssertionError("init-error");
    private static final IllegalStateException BODY = new IllegalStateException("body");
    private static final AssertionError BODY_ERROR = new AssertionError("body-error");
    private static int exceptionStarts, exceptionBodies, errorStarts, errorBodies;
    private static int bodyStarts, bodyCalls, bodyErrorStarts, bodyErrorCalls;
    private static boolean fail() { return true; }

    public static class InitException {
        static { exceptionStarts++; if (fail()) throw INIT; }
        public InitException() { exceptionBodies++; }
    }
    public static class InitError {
        static { errorStarts++; if (fail()) throw INIT_ERROR; }
        public InitError() { errorBodies++; }
    }
    public static class BodyException {
        static { bodyStarts++; }
        public BodyException() { bodyCalls++; throw BODY; }
    }
    public static class BodyError {
        static { bodyErrorStarts++; }
        public BodyError() { bodyErrorCalls++; throw BODY_ERROR; }
    }
    private static Throwable invoke(Constructor<?> constructor) {
        try { constructor.newInstance(); return null; }
        catch (Throwable error) { return error; }
    }
    private static boolean pooledClass(Throwable value, Class<?> expected) {
        Object firstClass = value.getClass();
        Object repeatedClass = value.getClass();
        Object literalClass = expected;
        return firstClass == repeatedClass && firstClass == literalClass;
    }
    private static IllegalStateException loanValue;
    private static int loanEvents, loanCalls;
    private static IllegalStateException loanGetter(boolean fail) {
        loanEvents = loanEvents * 10 + 1;
        if (fail) throw BODY;
        return loanValue;
    }
    private static int loanLater() {
        loanEvents = loanEvents * 10 + 2;
        loanValue = null;
        return 7;
    }
    private static boolean loanBorrow(Throwable value, int marker) {
        loanCalls++;
        return marker == 7 && value == BODY && "body".equals(value.getMessage());
    }
    private static boolean loanNull(Throwable value, int marker) {
        loanCalls++;
        return marker == 7 && value == null;
    }
    public static int run() throws Exception {
        Constructor<?> init = InitException.class.getConstructor();
        Constructor<?> initError = InitError.class.getConstructor();
        Constructor<?> body = BodyException.class.getConstructor();
        Constructor<?> bodyError = BodyError.class.getConstructor();
        if (exceptionStarts != 0 || errorStarts != 0 || bodyStarts != 0 || bodyErrorStarts != 0) return 1;

        Throwable first = invoke(init);
        if (first == null || first.getClass() != ExceptionInInitializerError.class) return 2;
        if (first.getMessage() != null || first.getCause() != INIT) return 3;
        Throwable second = invoke(init);
        if (second == null || second.getClass() != NoClassDefFoundError.class) return 4;
        if (!"Could not initialize class NativeReflectionFailuresProbe$InitException".equals(second.getMessage())) return 5;
        Throwable diagnostic = second.getCause();
        if (diagnostic == null || diagnostic.getClass() != ExceptionInInitializerError.class || diagnostic == first) return 6;
        if (diagnostic.getCause() != null || !"Exception java.lang.IllegalStateException: init [in thread \"main\"]".equals(diagnostic.getMessage())) return 7;
        Throwable third = null;
        try { new InitException(); }
        catch (Throwable error) { third = error; }
        if (third == null || third.getClass() != NoClassDefFoundError.class || third == second) return 8;
        if (third.getCause() != diagnostic || !third.getMessage().equals(second.getMessage())) return 9;
        if (exceptionStarts != 1 || exceptionBodies != 0) return 10;

        Throwable errorFirst = invoke(initError);
        if (errorFirst != INIT_ERROR) return 11;
        Throwable errorSecond = invoke(initError);
        if (errorSecond == null || errorSecond.getClass() != NoClassDefFoundError.class) return 12;
        if (!"Could not initialize class NativeReflectionFailuresProbe$InitError".equals(errorSecond.getMessage())) return 13;
        Throwable errorDiagnostic = errorSecond.getCause();
        if (errorDiagnostic == null || errorDiagnostic.getClass() != ExceptionInInitializerError.class || errorDiagnostic == INIT_ERROR) return 14;
        if (errorDiagnostic.getCause() != null || !"Exception java.lang.AssertionError: init-error [in thread \"main\"]".equals(errorDiagnostic.getMessage())) return 15;
        Throwable errorThird = null;
        try { new InitError(); }
        catch (Throwable error) { errorThird = error; }
        if (errorThird == null || errorThird.getClass() != NoClassDefFoundError.class || errorThird == errorSecond) return 16;
        if (errorThird.getCause() != errorDiagnostic || !errorThird.getMessage().equals(errorSecond.getMessage())) return 17;
        if (errorStarts != 1 || errorBodies != 0) return 18;

        Throwable bodyFirst = invoke(body);
        Throwable bodySecond = invoke(body);
        if (bodyFirst == null || bodySecond == null || bodyFirst.getClass() != InvocationTargetException.class || bodySecond.getClass() != InvocationTargetException.class) return 19;
        if (bodyFirst == bodySecond || bodyFirst.getMessage() != null || bodySecond.getMessage() != null) return 20;
        if (bodyFirst.getCause() != BODY || bodySecond.getCause() != BODY || bodyFirst.getCause() != bodySecond.getCause()) return 21;
        if (bodyStarts != 1 || bodyCalls != 2) return 22;

        Throwable bodyErrorFirst = invoke(bodyError);
        Throwable bodyErrorSecond = invoke(bodyError);
        if (bodyErrorFirst == null || bodyErrorSecond == null || bodyErrorFirst.getClass() != InvocationTargetException.class || bodyErrorSecond.getClass() != InvocationTargetException.class) return 23;
        if (bodyErrorFirst == bodyErrorSecond || bodyErrorFirst.getMessage() != null || bodyErrorSecond.getMessage() != null) return 24;
        if (bodyErrorFirst.getCause() != BODY_ERROR || bodyErrorSecond.getCause() != BODY_ERROR || bodyErrorFirst.getCause() != bodyErrorSecond.getCause()) return 25;
        if (bodyErrorStarts != 1 || bodyErrorCalls != 2) return 26;
        if (!pooledClass(first, ExceptionInInitializerError.class)) return 27;
        if (!pooledClass(second, NoClassDefFoundError.class) || !pooledClass(third, NoClassDefFoundError.class)) return 28;
        if (!pooledClass(diagnostic, ExceptionInInitializerError.class) || !pooledClass(errorDiagnostic, ExceptionInInitializerError.class)) return 29;
        if (!pooledClass(bodyFirst, InvocationTargetException.class) || !pooledClass(bodySecond, InvocationTargetException.class)) return 30;
        if (!pooledClass(bodyErrorFirst, InvocationTargetException.class) || !pooledClass(bodyErrorSecond, InvocationTargetException.class)) return 31;
        if (!pooledClass(INIT, IllegalStateException.class) || !pooledClass(BODY, IllegalStateException.class)) return 32;
        if (!pooledClass(INIT_ERROR, AssertionError.class) || !pooledClass(BODY_ERROR, AssertionError.class)) return 33;
        loanValue = BODY;
        loanEvents = 0;
        if (!loanBorrow(loanGetter(false), loanLater()) || loanEvents != 12 || loanCalls != 1 || loanValue != null) return 34;
        loanEvents = 0;
        if (!loanNull(loanGetter(false), loanLater()) || loanEvents != 12 || loanCalls != 2) return 35;
        loanValue = BODY;
        loanEvents = 0;
        try { loanBorrow(loanGetter(true), loanLater()); return 36; }
        catch (Throwable failure) {
            if (failure != BODY || loanEvents != 1 || loanCalls != 2 || loanValue != BODY) return 37;
        }
        return 0;
    }
}
