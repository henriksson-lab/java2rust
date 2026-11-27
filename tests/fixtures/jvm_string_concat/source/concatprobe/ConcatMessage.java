package concatprobe;

public class ConcatMessage extends IllegalArgumentException {
    public ConcatMessage(String prefix, String token) {
        super(prefix + token);
    }
}
