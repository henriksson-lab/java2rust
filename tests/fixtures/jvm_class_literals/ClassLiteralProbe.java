import java.util.Date;
import java.net.URL;
import java.io.File;

public class ClassLiteralProbe {
    public static final Class<Date> DATE_VALUE = Date.class;
    public static final Class<URL> URL_VALUE = URL.class;
    public static final Class<File[]> FILES_VALUE = File[].class;
    private Class<?> saved;
    public Class<?> dates(boolean choice) {
        if (choice) { return Date.class; }
        return java.sql.Date.class;
    }
    public boolean repeatedDate() { return Date.class == java.util.Date.class; }
    private Class<?> echo(Class<?> value) { saved = value; return value; }
    public Class<?> argument() { return echo(Date.class); }
    public void store() { saved = java.lang.String.class; }
    public Class<?> saved() { return saved; }
    public Class<?> files() { return File[].class; }
    public Class<?> source() { return LiteralTarget.class; }
    public static class String {}
    public Class<?> sourceString() { return String.class; }
    public Class<?> jdkString() { return java.lang.String.class; }
    public Class<?> primitive() { return int.class; }
    public Class<?> nothing() { return void.class; }
    public Class<?> sourceArray() { return LiteralTarget[].class; }
}
