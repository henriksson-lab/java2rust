public class TryLoopCompletionProbe {
    static int case_catch_only_continue_and_throw(){int s=0;for(int i=0;i<4;i++){try{if(i==1)continue;if(i==3)throw new IllegalArgumentException();s+=i;}catch(IllegalArgumentException e){s+=10;}}return s;}
    static int case_continue_from_catch(){int s=0;for(int i=0;i<3;i++){try{if(i==1)throw new IllegalArgumentException();s+=i;}catch(IllegalArgumentException e){s+=10;continue;}s+=100;}return s;}
    static String case_nested_label_and_finally(){int s=0,ou=0,iu=0;outer:for(int i=0;i<3;i++,ou++){for(int j=0;j<3;j++,iu++){try{if(j==1)continue outer;s++;}finally{s+=10;}}}return s+":"+ou+":"+iu;}
    static int calls;static int case_pending_return_evaluated_once_before_finally(){try{return ++calls;}finally{calls+=10;}} // observe f()+":"+calls
    static int case_finally_break_replaces_return(){for(int i=0;i<1;i++){try{return 7;}finally{break;}}return 9;}
    static boolean case_finally_throw_replaces_continue(){RuntimeException marker=new IllegalStateException("marker");try{for(int i=0;i<1;i++){try{continue;}finally{throw marker;}}}catch(RuntimeException e){return e==marker;}return false;}
    static String case_do_while_continue_condition_once(){int i=0,c=0,log=0;do{try{i++;continue;}finally{log=10*log+i;}}while(++c<3);return i+":"+c+":"+log;}
    static int case_internal_loop_does_not_escape_region(){int s=0;for(int i=0;i<2;i++){try{for(int j=0;j<3;j++){if(j==1)continue;s++;}s+=10;}catch(RuntimeException e){s=-100;}}return s;}

    static int switchAndNestedContinue() {
        int total = 0;
        for (int i = 0; i < 3; i++) {
            try {
                switch (i) {
                    case 0: total += 1; break;
                    default: total += 2; break;
                }
                try {
                    if (i < 2) { continue; }
                } finally {
                    total += 10;
                }
                total += 100;
            } finally {
                total += 1000;
            }
        }
        return total;
    }

    static int lambdaFinally;
    static int lambdaReturnIsolation() {
        int total = 0;
        for (int i = 0; i < 3; i++) {
            try {
                java.util.function.IntSupplier supplier = () -> {
                    try { return 5; }
                    finally { lambdaFinally++; }
                };
                total += supplier.getAsInt();
                if (i < 2) { continue; }
                total += 100;
            } finally {
                total += 10;
            }
        }
        return total;
    }

    static int resourceLog;
    static int resourceBodies;
    static int resourceCloses;
    static int resourceFinallys;
    static final class Resource implements AutoCloseable {
        int digit;
        Resource(int digit) { this.digit = digit; }
        public void close() {
            resourceLog = resourceLog * 10 + digit;
            resourceCloses++;
        }
    }
    static int resourceContinueFinally() {
        for (int i = 0; i < 3; i++) {
            try (Resource first = new Resource(1); Resource second = new Resource(2)) {
                resourceBodies++;
                continue;
            } finally {
                resourceFinallys++;
                resourceLog = resourceLog * 10 + 9;
            }
        }
        return resourceBodies * 100 + resourceCloses * 10 + resourceFinallys;
    }

    static final class Constructed {
        static Constructed seen;
        int value;
        Constructed() {
            seen = this;
            value = 1;
            for (int i = 0; i < 2; i++) {
                try {
                    value += 2;
                    return;
                } finally {
                    value += 10;
                }
            }
            value = 99;
        }
    }

    static int outerDoContinueThroughNestedLoop() {
        int n = 0;
        outer: do {
            while (true) {
                if (n > 10) { return -1; }
                try { n++; continue outer; }
                catch (RuntimeException expected) { }
            }
        } while (n < 3);
        return n;
    }
    static int innerUnlabelledContinueDoesNotEvaluateOuterCondition() {
        int outer = 0;
        int inner = 0;
        int conditions = 0;
        do {
            outer++;
            int i = 0;
            while (i < 3) {
                if (outer > 5 || inner > 20) { return -1; }
                i++;
                try { inner++; if (i < 3) { continue; } }
                catch (RuntimeException expected) { }
            }
        } while (++conditions < 2);
        return outer * 100 + inner * 10 + conditions;
    }

    static String finallyBreakStringReturn() {
        for (int i = 0; i < 1; i++) {
            try { { return "try"; } } finally { break; }
        }
        return "after";
    }
    static void failForCatch() { throw new IllegalArgumentException("bad"); }
    static String finallyBreakCatchReturn() {
        for (int i = 0; i < 1; i++) {
            try { failForCatch(); }
            catch (IllegalArgumentException expected) { return "catch"; }
            finally { break; }
        }
        return "after";
    }
    static String doWhileStringBuilder() {
        StringBuilder sb = new StringBuilder();
        int i = 0;
        do {
            try { sb.append(i); i++; if (i < 2) { continue; } sb.append("x"); }
            finally { sb.append("f"); }
        } while (i < 3);
        return sb.toString();
    }

    static class BasePhase {
        int base;
        BasePhase(int mode) {
            base = 1;
            if (mode == 0) { return; }
            for (int i = 0; i < 1; i++) {
                try { base += 2; return; }
                finally { base += 10; }
            }
            base = 99;
        }
    }
    static final class ChildPhase extends BasePhase {
        int child = 7;
        ChildPhase(int mode) { super(mode); child += 2; }
    }

    public static int run() {
        if (case_catch_only_continue_and_throw() != 12) { return 1; }
        if (case_continue_from_catch() != 212) { return 2; }
        if (!"63:3:3".equals(case_nested_label_and_finally())) { return 3; }
        calls = 0;
        int pending = case_pending_return_evaluated_once_before_finally();
        if (pending != 1 || calls != 11) { return 4; }
        if (case_finally_break_replaces_return() != 9) { return 5; }
        if (!case_finally_throw_replaces_continue()) { return 6; }
        if (!"3:3:123".equals(case_do_while_continue_condition_once())) { return 7; }
        if (case_internal_loop_does_not_escape_region() != 24) { return 8; }
        if (switchAndNestedContinue() != 3135) { return 9; }
        lambdaFinally = 0;
        if (lambdaReturnIsolation() != 145 || lambdaFinally != 3) { return 10; }
        resourceLog = 0;
        resourceBodies = 0;
        resourceCloses = 0;
        resourceFinallys = 0;
        if (resourceContinueFinally() != 363 || resourceLog != 219219219) { return 11; }
        Constructed.seen = null;
        Constructed constructed = new Constructed();
        if (constructed.value != 13 || Constructed.seen != constructed) { return 12; }
        if (outerDoContinueThroughNestedLoop() != 3
                || innerUnlabelledContinueDoesNotEvaluateOuterCondition() != 262) { return 13; }
        ChildPhase early = new ChildPhase(0);
        ChildPhase protectedReturn = new ChildPhase(1);
        if (early.base != 1 || early.child != 9
                || protectedReturn.base != 13 || protectedReturn.child != 9) { return 14; }
        if (!"after".equals(finallyBreakStringReturn())
                || !"after".equals(finallyBreakCatchReturn())
                || !"0f1xf2xf".equals(doWhileStringBuilder())) { return 15; }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
