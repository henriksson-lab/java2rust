public class CompoundAssignmentSemanticsProbe {
    static String trace = "";
    static int owners, indices, arrays, rhsCalls;
    static class Cell { int value; Cell(int value) { this.value=value; } }
    static Cell first, second;
    static int[] cells;
    static Cell owner() { trace += "O"; return owners++==0 ? first : second; }
    static Cell absent() { trace += "O"; return null; }
    static int rhs() { trace += "R"; rhsCalls++; return 3; }
    static int throwing() { trace += "R"; throw new IllegalStateException(); }
    static int[] array() { trace += "A"; arrays++; return cells; }
    static int index() { trace += "I"; indices++; return 0; }
    static int rebind() { trace += "R"; rhsCalls++; cells=new int[]{100}; return 5; }
    static void reset() { trace=""; owners=0; indices=0; arrays=0; rhsCalls=0; first=new Cell(10); second=new Cell(20); }
    static void row(String name, boolean pass) { System.out.println(name+":"+pass); if(!pass)throw new AssertionError(name); }
    static class ConstructorCell { int value=7; final int result; ConstructorCell(int delta) { result=(value+=delta); } }
    public static void main(String[] args) {
        reset(); int result=(owner().value+=rhs());
        row("compound-location-value",result==13 && first.value==13 && second.value==20 && owners==1 && rhsCalls==1 && trace.equals("OR"));
        reset(); result=(owner().value=owner().value+rhs());
        row("plain-two-locations",result==23 && first.value==23 && second.value==20 && owners==2 && rhsCalls==1 && trace.equals("OOR"));
        reset(); cells=new int[]{4}; int[] alias=cells; result=(array()[index()]+=rebind());
        row("array-captured-alias",result==9 && alias[0]==9 && cells[0]==100 && arrays==1 && indices==1 && rhsCalls==1 && trace.equals("AIR"));
        reset(); boolean caught=false; try { absent().value+=rhs(); } catch(NullPointerException e) { caught=true; }
        boolean compound=caught && trace.equals("O") && rhsCalls==0;
        reset(); caught=false; try { absent().value=rhs(); } catch(NullPointerException e) { caught=true; }
        row("field-null-order",compound && caught && trace.equals("OR") && rhsCalls==1);
        reset(); cells=null; caught=false; try { array()[index()]+=rhs(); } catch(NullPointerException e) { caught=true; }
        compound=caught && trace.equals("AI") && rhsCalls==0;
        reset(); cells=null; caught=false; try { array()[index()]=rhs(); } catch(NullPointerException e) { caught=true; }
        row("array-null-order",compound && caught && trace.equals("AIR") && rhsCalls==1);
        reset(); cells=new int[0]; caught=false; try { array()[index()]+=rhs(); } catch(ArrayIndexOutOfBoundsException e) { caught=true; }
        compound=caught && trace.equals("AI") && rhsCalls==0;
        reset(); cells=new int[0]; caught=false; try { array()[index()]=rhs(); } catch(ArrayIndexOutOfBoundsException e) { caught=true; }
        row("array-bounds-order",compound && caught && trace.equals("AIR") && rhsCalls==1);
        reset(); caught=false; try { absent().value+=throwing(); } catch(NullPointerException e) { caught=true; }
        compound=caught && trace.equals("O");
        reset(); caught=false; try { absent().value=throwing(); } catch(IllegalStateException e) { caught=true; }
        row("exception-precedence",compound && caught && trace.equals("OR"));
        byte b=127; b+=1; short s=32767; s*=2; char c=65535; c+=2;
        row("implicit-narrowing",b==-128 && s==-2 && c==1);
        int q=7; q+=3; boolean all=q==10; q=7;q-=3;all&=q==4;q=7;q*=3;all&=q==21;q=7;q/=3;all&=q==2;q=7;q%=3;all&=q==1;
        q=6;q&=3;all&=q==2;q=4;q|=3;all&=q==7;q=6;q^=3;all&=q==5;q=3;q<<=2;all&=q==12;q=-8;q>>=1;all&=q==-4;q=-8;q>>>=1;all&=q==2147483644;
        row("all-eleven-operators",all);
        ConstructorCell constructed=new ConstructorCell(5);
        row("constructor-value-store",constructed.value==12 && constructed.result==12);
    }
}
