package authprobe;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.reflect.InvocationTargetException;
import java.nio.file.Files;
import java.nio.file.Path;
public class Entry {
 private static Thread background;
 public static void startWorker(){background=new Thread(Owner::callHidden);background.start();}
 public static void joinWorker()throws InterruptedException{background.join();}
 public static void hot(){for(int i=0;i<20000;i++)Owner.callHidden();}
 public static void ordinary(){Owner.callHidden();new Owner().callInstance();new Owner(7);}
 public static void direct(){Bridge.invoke(1,null,new Object[0]);}
 public static void wrongMethod(){Owner.wrongMethod();}
 public static void reflection()throws Throwable{try{Bridge.class.getMethod("invoke",int.class,Object.class,Object[].class).invoke(null,1,null,new Object[0]);}catch(InvocationTargetException error){throw error.getCause();}}
 public static void handle()throws Throwable{Object ignored=MethodHandles.lookup().findStatic(Bridge.class,"invoke",MethodType.methodType(Object.class,int.class,Object.class,Object[].class)).invokeExact(1,(Object)null,new Object[0]);}
 public static void sourceReflection()throws Throwable{Owner.class.getMethod("callHidden").invoke(null);}
 public static void worker()throws Throwable{
  Throwable[] failure={null};Thread worker=new Thread(()->{try{Owner.callHidden();}catch(Throwable error){failure[0]=error;}});worker.start();worker.join();if(failure[0]!=null)throw failure[0];
 }
 public static void reenter(){Owner.outer();Owner.outerFake();}
 public static void otherLoader(String file)throws Throwable{
  byte[] bytes=Files.readAllBytes(Path.of(file));
  ClassLoader loader=new ClassLoader(Entry.class.getClassLoader()){
   protected Class<?> loadClass(String name,boolean resolve)throws ClassNotFoundException{
    if(!name.equals("authprobe.Owner"))return super.loadClass(name,resolve);
    Class<?> type=findLoadedClass(name);if(type==null)type=defineClass(name,bytes,0,bytes.length);if(resolve)resolveClass(type);return type;
   }
  };
  Class<?> clone=loader.loadClass("authprobe.Owner");if(clone==Owner.class)throw new AssertionError("same loader");
  try{clone.getMethod("callHidden").invoke(null);}catch(InvocationTargetException error){throw error.getCause();}
 }
 public static void onlyHidden(){Owner.callHidden();}
}
