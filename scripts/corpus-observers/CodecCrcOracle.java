import java.nio.ByteBuffer;
import java.util.zip.Checksum;

import org.apache.commons.codec.digest.PureJavaCrc32;
import org.apache.commons.codec.digest.PureJavaCrc32C;

public final class CodecCrcOracle {
    private static final class Crc32Child extends PureJavaCrc32 {
        private int resets;
        private int bulkCalls;

        @Override public void reset() {
            resets++;
            super.reset();
        }

        @Override public void update(byte[] input, int offset, int length) {
            bulkCalls++;
            super.update(input, offset, length);
        }
    }

    private static final class Crc32cChild extends PureJavaCrc32C {
        private int resets;
        private int bulkCalls;

        @Override public void reset() {
            resets++;
            super.reset();
        }

        @Override public void update(byte[] input, int offset, int length) {
            bulkCalls++;
            super.update(input, offset, length);
        }
    }

    private static final class Throwing extends PureJavaCrc32 {
        private final IllegalStateException failure = new IllegalStateException("bulk failure");

        @Override public void update(byte[] input, int offset, int length) {
            throw failure;
        }
    }

    private static final class Recording extends PureJavaCrc32 {
        private ByteBuffer buffer;
        private IllegalStateException failure;
        private byte[] priorInput;
        private String trace;

        void configure(ByteBuffer buffer, IllegalStateException failure) {
            this.buffer = buffer;
            this.failure = failure;
            trace = "";
        }

        @Override public void update(byte[] input, int offset, int length) {
            trace += offset + "," + length + "," + input.length + "," + input[offset] + ","
                    + (input == priorInput) + "," + buffer.position() + ";";
            if (priorInput != null && failure != null) {
                throw failure;
            }
            priorInput = input;
            super.update(input, offset, length);
        }
    }

    private static byte[] input() {
        byte[] bytes = new byte[56];
        for (int i = 0; i < bytes.length; i++) {
            bytes[i] = (byte) (i * 197 + 0x80);
        }
        return bytes;
    }

    private static void runChecksums(String name, Checksum checksum) {
        byte[] canonical = {49, 50, 51, 52, 53, 54, 55, 56, 57};
        checksum.update(canonical);
        System.out.println(name + "|canonical|" + checksum.getValue());
        byte[] bytes = input();
        for (int offset = 0; offset < 4; offset++) {
            for (int size = 0; size <= 33; size++) {
                checksum.reset();
                checksum.update(bytes, offset, size);
                long bulk = checksum.getValue();

                checksum.reset();
                int first = size / 3;
                int second = (size - first) / 2;
                checksum.update(bytes, offset, first);
                checksum.update(bytes, offset + first, second);
                checksum.update(bytes, offset + first + second, size - first - second);
                long chunked = checksum.getValue();

                checksum.reset();
                for (int i = offset; i < offset + size; i++) {
                    checksum.update(bytes[i] ^ 0x7edd1100);
                }
                System.out.println(name + "|slice|" + offset + "|" + size + "|" + bulk
                        + "|" + chunked + "|" + checksum.getValue());
            }
        }
        checksum.reset();
        checksum.update(Integer.MIN_VALUE);
        checksum.update(Integer.MAX_VALUE);
        checksum.update(-2);
        System.out.println(name + "|integers|" + checksum.getValue());
        checksum.reset();
        System.out.println(name + "|reset|" + checksum.getValue());
    }

    private static void boundary(String name, Checksum checksum, int label,
            byte[] bytes, int offset, int size) {
        checksum.reset();
        checksum.update(0x93);
        long before = checksum.getValue();
        String outcome = "ok";
        try {
            checksum.update(bytes, offset, size);
        } catch (ArrayIndexOutOfBoundsException error) {
            outcome = "bounds";
        } catch (NullPointerException error) {
            outcome = "null";
        }
        long after = checksum.getValue();
        checksum.update(0xe4);
        System.out.println(name + "|edge|" + label + "|" + outcome + "|" + before + "|" + after
                + "|" + checksum.getValue());
    }

    private static void runBoundaries(String name, Checksum checksum) {
        byte[] bytes = input();
        byte[] shortInput = {1, 2, 3, 4, 5, 6, 7, 8, 9};
        boundary(name, checksum, 0, bytes, -1, 1);
        boundary(name, checksum, 1, bytes, -1, 0);
        boundary(name, checksum, 2, bytes, bytes.length, 0);
        boundary(name, checksum, 3, bytes, bytes.length, 1);
        boundary(name, checksum, 4, shortInput, 0, 10);
        boundary(name, checksum, 5, shortInput, 0, 16);
        boundary(name, checksum, 6, bytes, 0, -1);
        boundary(name, checksum, 7, bytes, 3, -9);
        boundary(name, checksum, 8, bytes, 0, -8);
        boundary(name, checksum, 9, null, Integer.MIN_VALUE, 0);
        boundary(name, checksum, 10, null, 0, 1);
        boundary(name, checksum, 11, null, 0, -1);
        boundary(name, checksum, 12, new byte[0], Integer.MAX_VALUE - 7, 8);
        boundary(name, checksum, 13, bytes, 0, Integer.MIN_VALUE);
        try {
            checksum.update((byte[]) null);
            System.out.println(name + "|whole-null|ok");
        } catch (NullPointerException error) {
            System.out.println(name + "|whole-null|null");
        }
    }

    private static void dispatch() {
        Crc32Child a = new Crc32Child();
        Crc32cChild b = new Crc32cChild();
        Checksum first = a;
        Checksum second = b;
        System.out.println("child|constructor|" + a.resets + "|" + b.resets);
        first.reset();
        second.reset();
        first.update(input());
        second.update(input());
        first.update(ByteBuffer.allocate(0));
        second.update(ByteBuffer.allocate(0));
        System.out.println("child|dispatch|" + a.resets + "|" + b.resets + "|" + a.bulkCalls
                + "|" + b.bulkCalls + "|" + first.getValue() + "|" + second.getValue());
    }

    private static ByteBuffer buffer(int kind) {
        byte[] bytes = input();
        if (kind == 0) {
            ByteBuffer base = ByteBuffer.wrap(bytes);
            base.position(3);
            return base.slice();
        }
        if (kind == 1) {
            return ByteBuffer.wrap(bytes).asReadOnlyBuffer();
        }
        ByteBuffer direct = ByteBuffer.allocateDirect(bytes.length);
        for (int i = 0; i < bytes.length; i++) {
            direct.put(bytes[i]);
        }
        direct.clear();
        return direct;
    }

    private static void copiedChunks(boolean readOnly, boolean failOnSecond) {
        ByteBuffer storage = readOnly ? ByteBuffer.allocate(4097) : ByteBuffer.allocateDirect(4097);
        storage.put((byte) 17);
        storage.position(4096);
        storage.put((byte) -7);
        storage.clear();
        ByteBuffer view = readOnly ? storage.asReadOnlyBuffer() : storage;
        IllegalStateException failure = failOnSecond ? new IllegalStateException("second chunk") : null;
        Recording recording = new Recording();
        recording.configure(view, failure);
        Checksum checksum = recording;
        String outcome = "ok";
        try {
            checksum.update(view);
        } catch (IllegalStateException error) {
            outcome = error == failure ? "same" : "other";
        }
        System.out.println("chunks|" + readOnly + "|" + failOnSecond + "|" + outcome + "|"
                + recording.trace + "|" + view.position() + "|" + checksum.getValue());
    }

    private static void buffers(String name, Checksum checksum) {
        for (int kind = 0; kind < 3; kind++) {
            ByteBuffer bytes = buffer(kind);
            bytes.position(2);
            bytes.limit(18);
            checksum.reset();
            checksum.update(bytes);
            System.out.println(name + "|buffer|" + kind + "|" + bytes.position() + "|"
                    + bytes.limit() + "|" + checksum.getValue());

            Throwing throwing = new Throwing();
            Checksum virtual = throwing;
            bytes.position(2);
            try {
                virtual.update(bytes);
                System.out.println(name + "|buffer-failure|" + kind + "|ok");
            } catch (IllegalStateException error) {
                System.out.println(name + "|buffer-failure|" + kind + "|"
                        + (error == throwing.failure) + "|" + bytes.position() + "|" + bytes.limit()
                        + "|" + virtual.getValue());
            }
        }
    }

    public static void main(String[] args) {
        Checksum crc32 = new PureJavaCrc32();
        Checksum crc32c = new PureJavaCrc32C();
        runChecksums("crc32", crc32);
        runChecksums("crc32c", crc32c);
        runBoundaries("crc32", crc32);
        runBoundaries("crc32c", crc32c);
        dispatch();
        buffers("crc32", crc32);
        buffers("crc32c", crc32c);
        copiedChunks(false, false);
        copiedChunks(false, true);
        copiedChunks(true, false);
        copiedChunks(true, true);
    }
}
