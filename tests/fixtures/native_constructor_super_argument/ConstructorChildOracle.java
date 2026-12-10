public final class ConstructorChildOracle {
    public static void main(String[] args) {
        boolean checked = false;
        try { new ConstructorChildState<String>(null); }
        catch (IllegalArgumentException ex) { checked = true; }
        System.out.println(checked + "|" + new ConstructorChildState<String>(new String("value")).same());
    }
}
