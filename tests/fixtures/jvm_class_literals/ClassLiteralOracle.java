public class ClassLiteralOracle {
    public static void main(String[] args) {
        System.out.println("before=" + LiteralCounter.marks);
        ClassLiteralProbe probe = new ClassLiteralProbe();
        System.out.println("fields=" + (ClassLiteralProbe.DATE_VALUE == java.util.Date.class) + ":" + (ClassLiteralProbe.URL_VALUE == java.net.URL.class) + ":" + (ClassLiteralProbe.FILES_VALUE == java.io.File[].class));
        System.out.println("sites=" + (probe.dates(true) == java.util.Date.class) + ":" + (probe.dates(false) == java.sql.Date.class) + ":" + probe.repeatedDate());
        Class<?> argument = probe.argument();
        System.out.println("argument=" + (argument == java.util.Date.class) + ":" + (argument == probe.saved()));
        probe.store();
        System.out.println("store=" + (probe.saved() == java.lang.String.class));
        Class<?> files = probe.files();
        System.out.println("array=" + (files == java.io.File[].class) + ":" + (files.getComponentType() == java.io.File.class));
        System.out.println("source=" + (probe.source() == LiteralTarget.class));
        Class<?> shadow = probe.sourceString();
        Class<?> jdk = probe.jdkString();
        System.out.println("shadow=" + (shadow == ClassLiteralProbe.String.class) + ":" + (jdk == java.lang.String.class) + ":" + (shadow != jdk));
        System.out.println("literal-init=" + LiteralCounter.marks);
        System.out.println("active-init=" + LiteralTarget.ping() + ":" + LiteralCounter.marks);
    }
}
