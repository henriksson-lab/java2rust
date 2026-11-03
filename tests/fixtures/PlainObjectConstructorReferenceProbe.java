import java.util.function.Supplier;
public class PlainObjectConstructorReferenceProbe {
 static Supplier<Object> supplier(){return Object::new;}
 static Object direct(){return new Object();}
 static int run(){Supplier<Object> value=supplier();Object a=value.get();Object b=value.get();Object c=direct();return a!=null&&b!=null&&c!=null&&a!=b&&a!=c&&b!=c?0:1;}
 public static void main(String[] args){System.out.println(run());}
}
