package sweep.appendable;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStreamWriter;
import java.io.PrintStream;
import java.io.StringWriter;
import java.nio.charset.StandardCharsets;

class RelaySink implements Appendable {
    final StringBuilder text = new StringBuilder();
    Appendable next;
    boolean nullNext;
    boolean fail;
    int calls;
    Appendable result() { return nullNext ? null : next == null ? this : next; }
    public Appendable append(CharSequence value) throws IOException {
        calls++;
        if (fail) throw new IOException("stop");
        text.append(value);
        return result();
    }
    public Appendable append(char value) throws IOException {
        calls++;
        if (fail) throw new IOException("stop");
        text.append(value);
        return result();
    }
    public Appendable append(CharSequence value, int start, int end) throws IOException {
        calls++;
        if (fail) throw new IOException("stop");
        text.append(value, start, end);
        return result();
    }
}

public class AppendableContractsProbe {
    static int steps;
    static StringBuilder selected;
    static String tail() { steps++; return "tail"; }
    static String throwingTail() { steps++; throw new IllegalStateException("arg"); }
    static int bump() { selected.setCharAt(0, 'H'); return 0; }
    static <A extends Appendable> A chain(A sink, CharSequence value) throws IOException {
        sink.append(value).append('!');
        return sink;
    }
    static <A extends Appendable> A range(A sink, CharSequence value) throws IOException {
        sink.append(value, bump(), 3);
        return sink;
    }
    static <A extends Appendable> A nullRange(A sink) throws IOException {
        sink.append(null, 1, 3);
        return sink;
    }
    static <A extends Appendable> A unit(A sink, char value) throws IOException {
        sink.append(value);
        return sink;
    }
    static <A extends Appendable> void chainEffect(A sink) throws IOException {
        sink.append("q").append(tail());
    }
    static <A extends Appendable> void chainThrowingEffect(A sink) throws IOException {
        sink.append("z").append(throwingTail());
    }
    static <A extends Appendable> A badRange(A sink) throws IOException {
        sink.append(null, -7, 20);
        return sink;
    }
    public static int run() throws IOException {
        StringBuilder builder = new StringBuilder();
        if (chain(builder, "a") != builder || !"a!".equals(builder.toString())) return 1;
        StringBuffer buffer = new StringBuffer();
        if (chain(buffer, null) != buffer || !"null!".equals(buffer.toString())) return 2;
        StringWriter writer = new StringWriter();
        if (chain(writer, "w") != writer || !"w!".equals(writer.toString())) return 3;
        if (unit(builder, '\ud800') != builder || builder.charAt(2) != '\ud800') return 4;
        selected = new StringBuilder("abc");
        if (range(selected, selected) != selected || !"HbcHbc".equals(selected.toString())) return 5;
        StringBuilder nullText = new StringBuilder();
        if (nullRange(nullText) != nullText || !"ul".equals(nullText.toString())) return 6;
        RelaySink first = new RelaySink();
        RelaySink second = new RelaySink();
        first.next = second;
        if (chain(first, "x") != first || !"x".equals(first.text.toString()) || !"!".equals(second.text.toString())) return 7;
        if (first.calls != 1 || second.calls != 1) return 8;
        RelaySink missingResult = new RelaySink();
        missingResult.nullNext = true;
        try { chainEffect(missingResult); return 9; }
        catch (NullPointerException expected) { }
        if (steps != 1 || missingResult.calls != 1 || !"q".equals(missingResult.text.toString())) return 10;
        RelaySink failing = new RelaySink();
        failing.fail = true;
        try { chain(failing, "x"); return 11; }
        catch (IOException expected) { if (!"stop".equals(expected.getMessage())) return 12; }
        if (failing.calls != 1 || failing.text.length() != 0) return 13;
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        PrintStream print = new PrintStream(bytes);
        if (chain(print, "p") != print || bytes.size() != 2) return 14;
        byte[] data = bytes.toByteArray();
        if (data[0] != 'p' || data[1] != '!') return 15;
        print.close();
        if (chain(print, "ignored") != print || !print.checkError()) return 16;
        OutputStreamWriter closed = new OutputStreamWriter(new ByteArrayOutputStream(), StandardCharsets.UTF_8);
        closed.close();
        try { chain(closed, "x"); return 17; }
        catch (IOException expected) { }
        RelaySink nullableInput = new RelaySink();
        if (chain(nullableInput, null) != nullableInput || !"null!".equals(nullableInput.text.toString())) return 18;
        RelaySink nullableRange = new RelaySink();
        if (nullRange(nullableRange) != nullableRange || !"ul".equals(nullableRange.text.toString())) return 19;
        try { chainThrowingEffect(missingResult); return 20; }
        catch (IllegalStateException expected) { if (!"arg".equals(expected.getMessage())) return 21; }
        if (steps != 2 || missingResult.calls != 2 || !"qz".equals(missingResult.text.toString())) return 22;
        // The overriding method receives raw indices and performs its own
        // side effects/exception before the native builder validates bounds.
        try { badRange(failing); return 23; }
        catch (IOException expected) { if (!"stop".equals(expected.getMessage())) return 24; }
        if (failing.calls != 2 || failing.text.length() != 0) return 25;
        return 0;
    }
    public static void main(String[] args) throws IOException { System.out.println(run()); }
}
