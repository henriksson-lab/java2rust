import java.util.HashMap;
import java.util.Map;
import java.util.function.Supplier;
import org.apache.commons.cli.CommandLine;
import org.apache.commons.cli.Converter;
import org.apache.commons.cli.Option;
import org.apache.commons.cli.ParseException;
import org.apache.commons.cli.TypeHandler;

/** Thin original-API caller; no CLI parsing/conversion algorithm is replaced. */
public class CliGenericConverterOracle {
    // Deliberately no Cloneable or payload-copy API.
    static final class Token { int value; Token(int value) { this.value = value; } }
    static final class Sentinel extends Exception { Sentinel(String message) { super(message); } }
    static final class Stateful implements Converter<Token, Sentinel> {
        final Token token; int calls; boolean nullResult; Sentinel failure;
        Stateful(Token token) { this.token = token; }
        public Token apply(String text) throws Sentinel {
            calls++;
            if (failure != null) throw failure;
            if (nullResult) return null;
            token.value++;
            return token;
        }
    }
    static final class Fallback implements Supplier<Token> {
        final Token token; int calls;
        Fallback(Token token) { this.token = token; }
        public Token get() { calls++; return token; }
    }
    static final class Wrong implements Converter<Object, RuntimeException> {
        final String value = new String("wrong"); int calls;
        public Object apply(String text) { calls++; return value; }
    }
    static void check(boolean value, String message) { if (!value) throw new AssertionError(message); }
    static void row(String name, String value) { System.out.println(name + "=" + value); }
    @SuppressWarnings({"rawtypes", "unchecked"})
    public static void main(String[] args) throws Throwable {
        Token original = new Token(1);
        Stateful state = new Stateful(original);
        Map<Class<?>, Converter<?, ? extends Throwable>> map = new HashMap<Class<?>, Converter<?, ? extends Throwable>>();
        map.put(Token.class, state);
        TypeHandler handler = new TypeHandler(map);
        Converter<Token, ?> first = handler.getConverter(Token.class);
        Converter<Token, ?> alias = handler.getConverter(Token.class);
        check(first == state && alias == first && state.calls == 0, "lookup copies original SAM header without invoking it");
        check(first.apply("one") == original && alias.apply("two") == original, "typed aliases return same Token header");
        check(state.calls == 2 && original.value == 3, "shared converter state");
        row("mapAlias", "same|2|3");

        Token fallbackToken = new Token(9);
        Fallback fallback = new Fallback(fallbackToken);
        Supplier<Token> fallbackAlias = fallback;
        Option present = Option.builder("p").hasArg().converter(state).build();
        present.getValuesList().add("value");
        Option empty = Option.builder("e").hasArg().optionalArg(true).converter(state).build();
        CommandLine line = CommandLine.builder().addOption(present).addOption(empty).build();
        Token parsed = line.getParsedOptionValue(present, fallbackAlias);
        check(parsed == original && state.calls == 3 && fallback.calls == 0, "present value does not invoke fallback");
        original.value = 40;
        Object parsedAlias = line.getParsedOptionValue(present, fallbackAlias);
        check(parsedAlias == original && original.value == 41 && state.calls == 4, "escaping aliases retain mutable Token");
        check(line.<Token>getParsedOptionValue("missing", fallback) == fallbackToken, "absent selector fallback");
        check(line.<Token>getParsedOptionValue(empty, fallbackAlias) == fallbackToken, "present option with absent text fallback");
        fallbackToken.value = 50;
        Token absent = line.getParsedOptionValue((Option) null, fallback);
        check(absent == fallbackToken && absent.value == 50 && fallback.calls == 3 && state.calls == 4, "same retained lazy Supplier state");
        row("lazyBranches", "converter4|supplier3|sameToken41|sameFallback50");

        state.nullResult = true;
        Token nullResult = line.getParsedOptionValue(present, fallbackAlias);
        check(nullResult == null && state.calls == 5 && fallback.calls == 3, "converted null is not absent text");
        row("presentNull", "null|converter5|supplier3");
        state.nullResult = false;
        Sentinel sentinel = new Sentinel("checked"); state.failure = sentinel;
        boolean wrapped = false;
        try { line.<Token>getParsedOptionValue(present, fallback); }
        catch (ParseException error) { check(error.getCause() == sentinel, "original checked cause identity"); wrapped = true; }
        check(wrapped && state.calls == 6 && fallback.calls == 3, "actual CLI catches checked converter error");
        row("checkedFailure", "ParseException|sameCause|converter6");

        final int[] defaultThrows = {0};
        final IllegalStateException defaultSentinel = new IllegalStateException("default");
        Supplier<Token> throwingDefault = () -> { defaultThrows[0]++; throw defaultSentinel; };
        boolean outside = false, inside = false;
        try { line.<Token>getParsedOptionValue((Option) null, throwingDefault); }
        catch (IllegalStateException error) { check(error == defaultSentinel, "absent selector preserves thrown object"); outside = true; }
        try { line.<Token>getParsedOptionValue(empty, throwingDefault); }
        catch (ParseException error) { check(error.getCause() == defaultSentinel, "empty present option wraps original cause"); inside = true; }
        check(outside && inside && defaultThrows[0] == 2, "supplier exception boundary follows actual CLI control flow");
        row("supplierFailureBoundary", "outsideSame|insideWrappedSame|2");

        Wrong wrong = new Wrong();
        Map<Class<?>, Converter<?, ? extends Throwable>> wrongMap = new HashMap<Class<?>, Converter<?, ? extends Throwable>>();
        // Intentionally unchecked/heterogeneous Java boundary: result T is not
        // checked when obtaining the interface, only at a concrete result use.
        wrongMap.put(Integer.class, (Converter) wrong);
        Converter<Integer, ?> typed = new TypeHandler(wrongMap).getConverter(Integer.class);
        check(typed == (Object) wrong && wrong.calls == 0, "generic interface lookup does not cast result T");
        typed.apply("discarded");
        Object object = typed.apply("Object"); check(object == wrong.value, "Object use has no Integer result checkcast");
        boolean directCast = false;
        try { Integer number = typed.apply("Integer"); number.intValue(); }
        catch (ClassCastException expected) { directCast = true; }
        check(directCast && wrong.calls == 3, "concrete result checkcast follows exactly one invocation");
        Option wrongOption = Option.builder("w").hasArg().converter((Converter) wrong).build();
        wrongOption.getValuesList().add("value");
        CommandLine wrongLine = CommandLine.builder().addOption(wrongOption).build();
        wrongLine.<Integer>getParsedOptionValue(wrongOption);
        Object genericObject = wrongLine.getParsedOptionValue(wrongOption); check(genericObject == wrong.value, "generic CLI Object result remains erased");
        boolean callerCast = false;
        try { Integer number = wrongLine.getParsedOptionValue(wrongOption); number.intValue(); }
        catch (ClassCastException expected) { callerCast = true; }
        catch (ParseException wrongBoundary) { throw new AssertionError("result cast incorrectly moved inside CLI catch", wrongBoundary); }
        check(callerCast && wrong.calls == 6, "caller ClassCast stays outside CLI Throwable-to-ParseException wrapper");
        row("rawResultTiming", "sameInterface|discardedAndObject|callerClassCast|6");
    }
}
