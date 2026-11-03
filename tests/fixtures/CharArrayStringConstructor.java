
class CharArrayStringConstructor {
    private char[] letters;

    char[] getLetters() {
        return letters;
    }

    String fromLocal(String value) {
        char[] chars = value.toCharArray();
        return new String(chars);
    }

    String fromField() {
        return new String(letters);
    }

    String fromGetter() {
        return new String(getLetters());
    }
}
