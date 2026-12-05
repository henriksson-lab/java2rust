// Known compiled Charset boundary probe; native support is not yet proved.
import java.nio.ByteBuffer;
import java.nio.charset.*;
import org.apache.commons.codec.binary.Hex;
public class CodecHexKnownCharsetOracle {
    static final Error SIGNAL = new Error("factory sentinel");
    static class Known extends Charset {
        int encoders, decoders;
        Known() { super("UTF-8", null); }
        public boolean contains(Charset other) { return other == this; }
        public CharsetEncoder newEncoder() { encoders++; throw SIGNAL; }
        public CharsetDecoder newDecoder() { decoders++; throw SIGNAL; }
    }
    static void same(Error actual) { if (actual != SIGNAL) throw actual; }
    public static void main(String[] args) throws Exception {
        Known c = new Known();
        Hex h = new Hex(c);
        if (h.getCharset() != c || c == StandardCharsets.UTF_8 || !c.name().equals("UTF-8")) throw new Error("identity");
        System.out.println("identity=true");
        if (h.decode(new byte[0]).length != 0 || c.decoders != 0) throw new Error("empty decode");
        System.out.println("empty-decode=0,0");
        try { h.encode(new byte[0]); throw new Error("empty encode"); } catch (Error e) { same(e); }
        if (c.encoders != 1) throw new Error("empty encoder count");
        System.out.println("empty-encode=signal,1");
        try { h.encode(new byte[]{1}); throw new Error("encode"); } catch (Error e) { same(e); }
        try { h.encode((Object) ""); throw new Error("empty String"); } catch (Error e) { same(e); }
        try { h.encode((Object) "x"); throw new Error("String"); } catch (Error e) { same(e); }
        if (c.encoders != 4) throw new Error("encoder count");
        System.out.println("byte-and-string-encode=signal,4");
        try { h.decode(new byte[]{48,48}); throw new Error("decode"); } catch (Error e) { same(e); }
        if (c.decoders != 1) throw new Error("decoder count");
        System.out.println("byte-decode=signal,1");
        ByteBuffer encoded = ByteBuffer.wrap(new byte[]{48,48});
        try { h.decode(encoded); throw new Error("buffer decode"); } catch (Error e) { same(e); }
        if (encoded.position() != encoded.limit() || c.decoders != 2) throw new Error("decode state");
        System.out.println("buffer-decode=signal,2," + encoded.position());
        ByteBuffer bytes = ByteBuffer.wrap(new byte[]{1});
        try { h.encode(bytes); throw new Error("buffer encode"); } catch (Error e) { same(e); }
        if (bytes.position() != bytes.limit() || c.encoders != 5) throw new Error("encode state");
        System.out.println("buffer-encode=signal,5," + bytes.position());
    }
}
