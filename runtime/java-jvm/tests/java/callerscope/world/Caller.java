package world;
import java.lang.reflect.Constructor;
public class Caller {
 public static int initializations;
 public static CtorFunction originalReference(){return java.lang.reflect.Constructor::newInstance;}
 private static Object adapter(java.lang.reflect.Constructor<?> c,Object[]args)throws Throwable{return c.newInstance(args);}
 public static CtorFunction forwardedReference(){return Caller::adapter;}
 public static java.lang.invoke.MethodHandles.Lookup origin(){return java.lang.invoke.MethodHandles.lookup();}
 private static class Target {private Target(){} }
 public static Constructor<?> target()throws Exception{return Target.class.getDeclaredConstructor();}
 public static Object originalForeign(java.lang.reflect.Constructor<?> c)throws Exception{return c.newInstance();}
 public static Object originalConstructor()throws Exception{return target().newInstance();}
 public static Class<?> originalName(String name)throws Exception{return Class.forName(name);}
}
