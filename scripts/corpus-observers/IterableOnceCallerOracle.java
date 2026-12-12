import java.io.IOException;

public final class IterableOnceCallerOracle {
    public static void main(String[] args) throws IOException {
        System.out.print(IterableOnceCaller.direct());
        System.out.print(IterableOnceCaller.forLoop());
    }
}
