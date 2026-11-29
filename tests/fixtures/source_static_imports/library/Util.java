package library;
final class Util {
    static final String[] EMPTY = empty();
    private static String[] empty() {
        Values.noteInit();
        return new String[0];
    }
}
