package authprobe;
public class Owner {
 static Object staticValue=Bridge.invoke(3,null,new Object[0]);
 Object value=Bridge.invoke(4,this,new Object[0]);
 public Owner(){Bridge.invoke(5,this,new Object[0]);Bridge.invoke(6,this,new Object[0]);}
 public Owner(int ignored){Bridge.invoke(5,this,new Object[0]);Bridge.invoke(6,this,new Object[0]);}
 private static void hidden(){Bridge.invoke(1,null,new Object[0]);}
 private void instanceHidden(){Bridge.invoke(2,this,new Object[0]);}
 public static void callHidden(){hidden();}
 public void callInstance(){instanceHidden();}
 public static void wrongMethod(){Bridge.invoke(1,null,new Object[0]);}
 public static void outer(){Bridge.invoke(9,null,new Object[0]);}
 public static void inner(){Bridge.invoke(10,null,new Object[0]);}
 public static void outerFake(){Bridge.invoke(11,null,new Object[0]);}
}
