public class StaticFieldNamespaceProbe {
 static class Slot {}
 static int slot;
 void update(int value){slot=value;}
 int read(){return slot;}
 Slot create(){return new Slot();}
 public static int run(){StaticFieldNamespaceProbe p=new StaticFieldNamespaceProbe();p.update(7);if(p.read()!=7)return 1;p.create();p.update(11);return p.read()==11?0:2;}
 public static void main(String[] args){System.out.println(run());}
}
