import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.util.Date;

public final class NativePlainFacadeReceiverProbe {
    static final class Holder {
        Date date;
        Charset charset;
        Charset getCharset() { return charset; }
        String charsetName() { return this.charset.name(); }
    }

    static final Holder holder = new Holder();
    static int receiverReads;
    static int argumentReads;
    static Date staticDate;
    static int staticArgumentReads;
    static Object castSource;
    static int castReceiverReads;
    static int castArgumentReads;

    static Holder receiver() { receiverReads++; return holder; }
    static long replaceArgument(long value) {
        argumentReads++;
        holder.date = new Date(100);
        return value;
    }
    static long throwingArgument() {
        argumentReads++;
        holder.date = new Date(200);
        throw new IllegalArgumentException("argument-first");
    }

    static long replaceStaticDateArgument(long value) {
        staticArgumentReads++;
        staticDate = new Date(100);
        return value;
    }

    static int staticDateRebinding() {
        staticDate = new Date(1);
        Date original = staticDate;
        staticArgumentReads = 0;
        NativePlainFacadeReceiverProbe.staticDate.setTime(replaceStaticDateArgument(22));
        if (staticArgumentReads != 1) return 30;
        if (original.getTime() != 22 || staticDate.getTime() != 100) return 31;
        if (original == staticDate) return 32;

        staticDate = null;
        staticArgumentReads = 0;
        try {
            NativePlainFacadeReceiverProbe.staticDate.setTime(replaceStaticDateArgument(33));
            return 33;
        } catch (NullPointerException expected) { }
        if (staticArgumentReads != 1 || staticDate.getTime() != 100) return 34;
        return 0;
    }

    static Object castReceiver() {
        castReceiverReads++;
        return castSource;
    }

    static long replaceCastSourceArgument(long value) {
        castArgumentReads++;
        castSource = new Date(100);
        return value;
    }

    static int castReceiverRebinding() {
        Date original = new Date(1);
        castSource = original;
        castReceiverReads = 0;
        castArgumentReads = 0;
        ((Date) castReceiver()).setTime(replaceCastSourceArgument(22));
        if (castReceiverReads != 1 || castArgumentReads != 1) return 40;
        if (original.getTime() != 22 || ((Date) castSource).getTime() != 100) return 41;
        if (original == castSource) return 42;

        castSource = null;
        castReceiverReads = 0;
        castArgumentReads = 0;
        try {
            ((Date) castReceiver()).setTime(replaceCastSourceArgument(33));
            return 43;
        } catch (NullPointerException expected) { }
        if (castReceiverReads != 1 || castArgumentReads != 1
                || ((Date) castSource).getTime() != 100) return 44;
        return 0;
    }

    static boolean appended(Charset value, String expected) {
        return expected.equals("charset=" + value);
    }

    public static int run() {
        holder.date = new Date(1);
        Date original = holder.date;
        receiverReads = 0;
        argumentReads = 0;
        receiver().date.setTime(replaceArgument(22));
        if (receiverReads != 1 || argumentReads != 1) return 1;
        if (original.getTime() != 22 || holder.date.getTime() != 100) return 2;
        if (original == holder.date) return 3;

        holder.date = null;
        receiverReads = 0;
        argumentReads = 0;
        try {
            receiver().date.setTime(replaceArgument(33));
            return 4;
        } catch (NullPointerException expected) { }
        if (receiverReads != 1 || argumentReads != 1 || holder.date.getTime() != 100) return 5;

        holder.date = null;
        receiverReads = 0;
        argumentReads = 0;
        try {
            receiver().date.setTime(throwingArgument());
            return 6;
        } catch (IllegalArgumentException expected) {
            if (!"argument-first".equals(expected.getMessage())) return 7;
        }
        if (receiverReads != 1 || argumentReads != 1 || holder.date.getTime() != 200) return 8;

        if (!appended(StandardCharsets.US_ASCII, "charset=US-ASCII")) return 21;
        if (!appended(StandardCharsets.ISO_8859_1, "charset=ISO-8859-1")) return 22;
        if (!appended(StandardCharsets.UTF_8, "charset=UTF-8")) return 23;
        if (!appended(StandardCharsets.UTF_16, "charset=UTF-16")) return 24;
        if (!appended(StandardCharsets.UTF_16BE, "charset=UTF-16BE")) return 25;
        if (!appended(StandardCharsets.UTF_16LE, "charset=UTF-16LE")) return 26;
        if (!appended(null, "charset=null")) return 27;
        holder.charset = StandardCharsets.UTF_8;
        if (!"UTF-8".equals(holder.charsetName())) return 9;
        if (!"charset=UTF-8".equals("charset=" + holder.getCharset())) return 20;
        holder.charset = null;
        if (holder.getCharset() != null) return 10;
        if (!"charset=null".equals("charset=" + holder.getCharset())) return 11;
        try {
            holder.charsetName();
            return 12;
        } catch (NullPointerException expected) {
            if (!"Cannot invoke \"java.nio.charset.Charset.name()\" because \"this.charset\" is null"
                    .equals(expected.getMessage())) return 13;
        }
        try {
            "x".getBytes(holder.charset);
            return 14;
        } catch (NullPointerException expected) {
            if (expected.getMessage() != null) return 15;
        }
        int staticDateCode = staticDateRebinding();
        if (staticDateCode != 0) return staticDateCode;
        int castReceiverCode = castReceiverRebinding();
        if (castReceiverCode != 0) return castReceiverCode;
        return 0;
    }

    public static void main(String[] args) {
        int code = run();
        if (code != 0) throw new AssertionError(code);
        System.out.println(0);
    }
}
