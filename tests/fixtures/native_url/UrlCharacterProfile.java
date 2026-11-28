import java.io.DataOutputStream;
/** Fixed character properties, not example URL results or a parser algorithm. */
public class UrlCharacterProfile {
    public static void main(String[] args) throws Exception {
        for (int cp=0x10000; cp<=Character.MAX_CODE_POINT; cp++) {
            if (Character.isWhitespace(cp)) throw new IllegalStateException("supplementary whitespace needs a profile extension");
        }
        DataOutputStream output = new DataOutputStream(System.out);
        output.writeBytes("JURLCH02");
        for (int value=0; value<=0xffff; value++) {
            char unit = (char) value;
            int digit = Character.digit(unit, 10);
            if (Character.isDigit(unit)!=(digit>=0)) throw new IllegalStateException("digit property mismatch");
            int flags = digit+1;
            if (Character.isLetter(unit)) flags|=0x80;
            if (Character.isWhitespace(unit)) flags|=0x40;
            output.writeByte(flags);
            output.writeByte(Character.digit(unit, 16)+1);
        }
        output.flush();
    }
}
