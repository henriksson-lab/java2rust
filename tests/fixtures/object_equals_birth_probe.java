import java.util.List;import java.util.ArrayList;
class ObjectEqualsBirthProbe {
 static class Key {int mode;int calls;Key(int mode){this.mode=mode;}public boolean equals(Object other){calls++;if(mode==1)throw new IllegalStateException("query");return other!=null&&this==other;}}
 static class Plain {int value=7;}
 static Key key(int mode){return new Key(mode);}static Plain plain(){return new Plain();}
 static Object expose(Key key){return key;}static Object exposePlain(Plain value){return value;}static Object exposeString(String value){return value;}
 static List capture(Key key){List out=new ArrayList();out.add(expose(key));return out;}
 static List capturePlain(Plain value){List out=new ArrayList();out.add(exposePlain(value));return out;}
 static List captureString(String value){List out=new ArrayList();out.add(exposeString(value));return out;}
 static boolean nullable(Key key){return key.equals(null);}
 public static void main(String[] args){Key key=key(0);if(!key.equals(expose(key)))throw new AssertionError();if(nullable(key))throw new AssertionError();Plain a=plain(),b=plain();if(exposePlain(a)==exposePlain(b))throw new AssertionError();if(capture(key).size()!=1)throw new AssertionError();}
}