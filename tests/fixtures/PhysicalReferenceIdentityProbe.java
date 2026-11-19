interface PhysicalIdentityProducer<T,E extends Throwable> { T apply(String value) throws E; }
class PhysicalIdentityToken {
 int value;
 PhysicalIdentityToken(int value) { this.value=value; }
 public boolean equals(Object other) { PhysicalReferenceIdentityProbe.equalsCalls++; return true; }
}
class PhysicalIdentitySource implements PhysicalIdentityProducer<PhysicalIdentityToken,RuntimeException> {
 final PhysicalIdentityToken value; int calls;
 PhysicalIdentitySource(PhysicalIdentityToken value) { this.value=value; }
 public PhysicalIdentityToken apply(String input) { calls++; return value; }
}
class PhysicalIdentityTextSource implements PhysicalIdentityProducer<String,RuntimeException> {
 public String apply(String input) { return input; }
}
class PhysicalIdentityHolder { PhysicalIdentityToken token; String text; }
public class PhysicalReferenceIdentityProbe {
 static PhysicalIdentityToken root;
 static PhysicalIdentityHolder rootedHolder;
 static int phase; static int equalsCalls;
 static void check(boolean value,String message) { if(!value)throw new IllegalStateException(message); }
 static <T>T invoke(PhysicalIdentityProducer<T,?> source) throws Throwable { return source.apply("input"); }
 static PhysicalIdentityToken replace(PhysicalIdentityHolder holder,PhysicalIdentityToken replacement) {
  phase=phase*10+2; PhysicalIdentityToken old=holder.token;holder.token=replacement;return old;
 }
 static PhysicalIdentityToken left(PhysicalIdentityHolder holder) { phase=phase*10+1;return holder.token; }
 static PhysicalIdentityToken failRight(PhysicalIdentityHolder holder,PhysicalIdentityToken replacement) {
  phase=phase*10+3;holder.token=replacement;throw new IllegalStateException("right");
 }
 static PhysicalIdentityToken failLeft() { phase=phase*10+4;throw new IllegalStateException("left"); }
 static PhysicalIdentityToken nullRight() { phase=phase*10+5;return null; }
 static PhysicalIdentityToken replaceArray(PhysicalIdentityToken[] values,PhysicalIdentityToken replacement) {
  PhysicalIdentityToken old=values[0];values[0]=replacement;return old;
 }
 public static int run() throws Throwable {
  equalsCalls=0;phase=0;
  PhysicalIdentityToken token=new PhysicalIdentityToken(7),other=new PhysicalIdentityToken(7);root=token;
  PhysicalIdentitySource source=new PhysicalIdentitySource(token);
  check(invoke(source)==token,"erased generic result keeps Token identity");
  check(token==invoke(source),"opposite operand order");
  check(invoke(source)!=other,"equal-looking distinct source object");
  Object wrong=invoke(new PhysicalIdentityTextSource());
  check(wrong!=token && token!=wrong,"different runtime type compares without narrowing");
  check(source.calls==3 && equalsCalls==0,"reference comparison invokes no equals");
  PhysicalIdentityHolder holder=new PhysicalIdentityHolder();rootedHolder=holder;holder.token=token;
  phase=0;check(left(holder)==replace(holder,other),"ordered calls retain left owner");check(phase==12 && holder.token==other,"operands evaluated once in order");
  holder.token=token;phase=0;check(holder.token==replace(holder,other),"field loan ends before reentrant RHS");check(phase==2 && holder.token==other,"field RHS mutation retained");
  holder.token=token;phase=0;boolean rightThrew=false;
  try { boolean ignored=holder.token==failRight(holder,other); }catch(IllegalStateException expected){rightThrew=true;}
  check(rightThrew && phase==3 && holder.token==other,"RHS exception after mutation");
  phase=0;boolean leftThrew=false;
  try { boolean ignored=failLeft()==replace(holder,token); }catch(IllegalStateException expected){leftThrew=true;}
  check(leftThrew && phase==4 && holder.token==other,"LHS exception skips RHS");
  holder.token=null;phase=0;check(holder.token==nullRight(),"two null references");check(phase==5,"null left still evaluates RHS");
  check(holder.token!=token && token!=holder.token,"null and present both orders");
  holder.text=new String("same");Object text=holder.text;
  check(text==holder.text && holder.text==text,"String field header and Object identity");
  String distinct=new String("same");check(text!=distinct && distinct!=text,"equal text is not identity");
  holder.text=null;check(text!=holder.text && holder.text!=text,"nullable String field geometry");
  PhysicalIdentityProducer<PhysicalIdentityToken,RuntimeException> producer=source;Object producerObject=source;
  check(producer==producerObject && producerObject==producer,"interface reference keeps concrete owner");
  PhysicalIdentityToken[] values={token};check(values[0]==replaceArray(values,other),"array element owner survives RHS mutation");check(values[0]==other,"array changed independently");
  check(equalsCalls==0,"no user Object operations during identity");return 23;
 }
 public static void main(String[] args)throws Throwable { if(run()!=23)throw new IllegalStateException("result");System.out.println("0"); }
}
