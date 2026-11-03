public class FacadeFieldRebindProbe {
 static class Action {}
 static class Counter {int value;void bump(int amount){value+=amount;}}
 java.util.function.IntConsumer action;
 void set(java.util.function.IntConsumer value){this.action=value;}
 void execute(int value){action.accept(value);}
 public static int run(){FacadeFieldRebindProbe p=new FacadeFieldRebindProbe();Counter c=new Counter();p.set(v->c.bump(v));p.execute(3);if(c.value!=3)return 1;java.util.function.IntConsumer retained=p.action;p.set(v->c.bump(v*2));p.execute(4);retained.accept(5);if(c.value!=16)return 2;p.set(null);try{p.execute(1);return 3;}catch(NullPointerException expected){}return 0;}
 public static void main(String[] args){System.out.println(run());}
}
