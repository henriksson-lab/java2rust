package world;
import java.lang.invoke.MethodHandles;
import java.lang.reflect.Constructor;
public class LookupHost {
 public static MethodHandles.Lookup forCaller(Class<?> caller)throws Exception {
  return MethodHandles.privateLookupIn(caller,MethodHandles.lookup());
 }
 public static Object direct(Constructor<?> c)throws Exception{return c.newInstance();}
}
