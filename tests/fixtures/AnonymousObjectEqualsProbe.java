public class AnonymousObjectEqualsProbe {
 static int calls;
 static Object make(){return new Object(){@Override public boolean equals(Object other){calls++;return other==null;}};}
 static int run(){calls=0;Object value=make();boolean answer=value.equals(null);return answer&&calls==1?0:1;}
 public static void main(String[] args){System.out.println(run());}
}
