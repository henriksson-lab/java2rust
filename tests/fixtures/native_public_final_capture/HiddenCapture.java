public final class HiddenCapture extends PublicFinalCapture<String> {
    public final String payload;

    public HiddenCapture(String original, String hidden) {
        super(original);
        payload = hidden;
    }
}
