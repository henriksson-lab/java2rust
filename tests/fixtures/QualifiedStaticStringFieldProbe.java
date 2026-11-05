public class QualifiedStaticStringFieldProbe {
    static class String {}
    static java.lang.String empty = "";
    static java.lang.String text = "native";
    static java.lang.String fresh = new java.lang.String("");
    static java.lang.String nullable = null;
    static java.lang.String units = "\uD800";
    static void row(java.lang.String label, boolean pass) {System.out.println(label+":"+pass);if(!pass)throw new AssertionError(label);}
    public static void main(java.lang.String[] args) {
        row("initial-literals-interned",empty=="" && text=="native");
        row("initial-fresh-distinct",fresh!=empty && fresh.equals(empty));
        row("initial-null",nullable==null);
        row("initial-utf16-interned",units=="\uD800" && units.length()==1 && units.charAt(0)=='\uD800');
    }
}
