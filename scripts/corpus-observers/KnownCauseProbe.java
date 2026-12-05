package acceptance;
import org.apache.commons.codec.EncoderException;
import org.apache.commons.codec.DecoderException;
public class KnownCauseProbe {
    static int textCalls;
    static class KnownCause extends Exception {
        KnownCause() { super("inner message must not replace virtual text"); }
        @Override public String toString() { textCalls++; return "known cause render"; }
    }
    public static int run() {
        KnownCause cause = new KnownCause();
        EncoderException encoder = new EncoderException(cause);
        if (!"known cause render".equals(encoder.getMessage())) return 1;
        if (encoder.getCause() != cause || textCalls != 1) return 2;
        DecoderException decoder = new DecoderException(cause);
        if (!"known cause render".equals(decoder.getMessage())) return 3;
        if (decoder.getCause() != cause || textCalls != 2) return 4;
        EncoderException encoderNull = new EncoderException((Throwable) null);
        DecoderException decoderNull = new DecoderException((Throwable) null);
        if (encoderNull.getMessage() != null || encoderNull.getCause() != null) return 5;
        if (decoderNull.getMessage() != null || decoderNull.getCause() != null) return 6;
        EncoderException explicitEncoder = new EncoderException("explicit message", cause);
        DecoderException explicitDecoder = new DecoderException("explicit message", cause);
        if (!"explicit message".equals(explicitEncoder.getMessage()) || explicitEncoder.getCause() != cause) return 7;
        if (!"explicit message".equals(explicitDecoder.getMessage()) || explicitDecoder.getCause() != cause) return 8;
        if (textCalls != 2) return 9;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
