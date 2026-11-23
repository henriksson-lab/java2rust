import java.lang.reflect.*;import java.util.*;
public final class JdkMemberTypeProbe {
 static void visit(Class<?> type,Set<Class<?>>seen,SortedSet<String>visible){
  if(type==null||!seen.add(type))return;
  Class<?>[] declared=type.getDeclaredClasses();Arrays.sort(declared,Comparator.comparing(Class::getName));
  System.out.println("owner="+type.getName());
  for(Class<?> child:declared){int modifiers=child.getModifiers();boolean inherited=Modifier.isPublic(modifiers)||Modifier.isProtected(modifiers);
   System.out.println("declared="+child.getName()+"|"+Modifier.toString(modifiers)+"|publicProtected="+inherited);
   if(inherited)visible.add(child.getSimpleName()+"="+child.getName());
  }
  visit(type.getSuperclass(),seen,visible);Class<?>[]interfaces=type.getInterfaces();Arrays.sort(interfaces,Comparator.comparing(Class::getName));for(Class<?> parent:interfaces)visit(parent,seen,visible);
 }
 public static void main(String[]args)throws Exception{
  SortedSet<String>visible=new TreeSet<>();visit(Class.forName("java.text.ParseException"),new HashSet<>(),visible);
  System.out.println("publicProtectedClosure="+visible);if(!visible.isEmpty())throw new AssertionError(visible);
  System.out.println("PASS");
 }
}
