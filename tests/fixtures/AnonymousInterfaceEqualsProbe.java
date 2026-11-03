public class AnonymousInterfaceEqualsProbe {
 interface Read {int get();}
 static int calls;
 static Read make(){return new Read(){public int get(){return 7;}@Override public boolean equals(Object other){calls++;return other==null;}};}
 static int run(){calls=0;Read value=make();Object erased=value;boolean answer=erased.equals(null);return answer&&calls==1&&value.get()==7?0:1;}
 public static void main(String[] args){System.out.println(run());}
}
