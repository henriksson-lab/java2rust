interface ManagedGetter<T,E extends Throwable> { T apply(String value) throws E; }
class ManagedSink { ManagedGetter<?,?> saved; ManagedSink consume(ManagedGetter<?,?> value,int n) { saved=value; ProducerResultManagedProbe.seen=n;return this; } }
class ProducerResultManagedProbe {
 static int effects; static int calls; static int seen;
 static ManagedGetter<?,?> create(boolean fail) { calls++; effects=effects*10+1; if(fail)throw new IllegalStateException("factory");return null; }
 static ManagedGetter<?,?> pure() { calls++;effects=effects*10+3;return null; }
 static int later() { effects=effects*10+2;return 9; }
 static int run() {
  ManagedSink sink=new ManagedSink();
  try { sink.consume(create(true),later()); return 1; } catch(IllegalStateException expected) {}
  if(effects!=1 || calls!=1 || seen!=0) return 2;
  sink.consume(create(false),later());if(effects!=112 || calls!=2 || seen!=9 || sink.saved!=null)return 3;
  sink.consume(pure(),later());if(effects!=11232 || calls!=3 || seen!=9 || sink.saved!=null)return 4;
  return 0;
 }
 public static void main(String[] args){int result=run();if(result!=0)throw new AssertionError(result);System.out.println(0);}
}
