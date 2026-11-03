
class JavaStringUppercaseCharArrayReplace {
    String normalize(String value) {
        return value.toUpperCase().replace("X", "23");
    }

    int count(String value) {
        char[] chars = value.toCharArray();
        return chars.length;
    }
}
