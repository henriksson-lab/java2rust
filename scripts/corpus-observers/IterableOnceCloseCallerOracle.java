import java.io.IOException;

public final class IterableOnceCloseCallerOracle {
    public static void main(String[] args) throws IOException {
        System.out.println("close-original|" + IterableOnceCloseCaller.closesOriginalReceiver());
    }
}
