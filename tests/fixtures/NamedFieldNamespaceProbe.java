public class NamedFieldNamespaceProbe {
 static class OptionComparator {}
 int optionComparator=2;
 void set(int value){this.optionComparator=value;}
 int get(){return optionComparator;}
 OptionComparator create(){return new OptionComparator();}
 public static int run(){NamedFieldNamespaceProbe p=new NamedFieldNamespaceProbe();p.set(7);if(p.get()!=7)return 1;p.set(11);if(p.get()!=11)return 2;p.create();return 0;}
 public static void main(String[] args){System.out.println(run());}
}
