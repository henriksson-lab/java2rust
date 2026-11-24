public class CallbackBodyOracle {
    private static String hex(String value) {
        StringBuilder result = new StringBuilder();
        String digits = "0123456789abcdef";
        for (int i = 0; i < value.length(); i++) {
            int unit = value.charAt(i);
            for (int shift = 12; shift >= 0; shift -= 4) { result.append(digits.charAt((unit >> shift) & 15)); }
        }
        return result.toString();
    }
    public static void main(String[] args) {
        CallbackBodyProbe probe = new CallbackBodyProbe(11);
        System.out.println("created=" + probe.get() + ":" + (int) probe.first() + ":" + probe.sum());
        char[] alias = probe.getUnits();
        alias[0] = '\ud800';
        System.out.println("alias=" + (alias == probe.getUnits()) + ":" + (int) probe.first() + ":" + probe.sum());
        probe.set(-3);
        probe.write('@');
        System.out.println("mutated=" + probe.get() + ":" + (int) probe.first() + ":" + probe.sum());
        StringBuilder shifts = new StringBuilder("shift=");
        int[] distances = {0, 1, 31, 32, 33, -1, Integer.MIN_VALUE, Integer.MAX_VALUE, 63};
        for (int i = 0; i < distances.length; i++) {
            if (i != 0) { shifts.append(':'); }
            shifts.append(probe.shift(distances[i]));
        }
        System.out.println(shifts);
        boolean orSkipped = probe.orLazy(true, null);
        boolean andSkipped = probe.andLazy(false, null);
        boolean orNull = false;
        boolean andNull = false;
        try { probe.orLazy(false, null); } catch (NullPointerException expected) { orNull = true; }
        try { probe.andLazy(true, null); } catch (NullPointerException expected) { andNull = true; }
        int before = probe.get();
        boolean orCalled = probe.orLazy(false, probe);
        boolean andCalled = probe.andLazy(true, probe);
        boolean orStillSkipped = probe.orLazy(true, probe);
        boolean andStillSkipped = probe.andLazy(false, probe);
        System.out.println("lazy=" + orSkipped + ":" + andSkipped + ":" + orNull + ":" + andNull + ":" + orCalled + ":" + andCalled + ":" + orStillSkipped + ":" + andStillSkipped + ":" + (probe.get() - before));
        System.out.println("composed=" + probe.classified('@') + ":" + probe.classified('A') + ":" + probe.classified('#') + ":" + probe.guarded('@') + ":" + probe.guarded('A') + ":" + probe.formatted('x', 'y') + ":" + probe.parsedPlus("41", 1));
        try { probe.parsedPlus("bad", 1); throw new AssertionError("missing parse failure"); }
        catch (NumberFormatException expected) { System.out.println("parse=" + expected.getClass().getName() + ":" + expected.getMessage()); }
        String label = probe.label();
        System.out.println("label=" + label + ":" + (label == probe.maybe(true)) + ":" + (probe.maybe(false) == null));
        probe.check(false);
        try {
            probe.check(true);
            throw new AssertionError("missing exception");
        } catch (IllegalArgumentException expected) {
            System.out.println("error=" + expected.getClass().getName() + ":" + expected.getMessage());
        }
        CallbackBodyProbe second = new CallbackBodyProbe(5);
        System.out.println("fresh=" + second.get() + ":" + (int) second.first() + ":" + (alias != second.getUnits()));
        System.out.println("fields=" + probe.readHidden(probe) + ":" + probe.readDerivedHidden(probe) + ":" + probe.readInherited(probe) + ":" + (probe.getKept() == probe));
        probe.writeHidden(probe, 42); probe.writeDerivedHidden(probe, 43);
        System.out.println("hidden=" + ((CallbackFieldBase) probe).hidden + ":" + ((CallbackFieldDerived) probe).hidden + ":" + probe.readHidden(probe) + ":" + probe.readDerivedHidden(probe));
        Object returned = probe.transfer(probe, label);
        boolean retained = returned == label && probe.baseAlias(probe) == label;
        boolean otherNull = probe.derivedAlias(probe) == null;
        boolean nullReturn = probe.transfer(probe, null) == null;
        System.out.println("references=" + retained + ":" + otherNull + ":" + nullReturn + ":" + (probe.baseAlias(probe) == null));
        int folded = probe.staticConstant(null); String constant = probe.constantText(null);
        System.out.println("constants-null=" + folded + ":" + hex(constant) + ":" + probe.outerConstant() + ":" + CallbackBodyProbe.qualifierCalls + ":" + CallbackBodyProbe.marks);
        int instance = probe.instanceConstant(probe); boolean instanceNull = false;
        try { probe.instanceConstant(null); } catch (NullPointerException expected) { instanceNull = true; }
        CallbackConstantOwner owner = new CallbackConstantOwner();
        System.out.println("constants-live=" + instance + ":" + instanceNull + ":" + probe.staticConstant(owner) + ":" + CallbackBodyProbe.qualifierCalls + ":" + CallbackBodyProbe.marks);
        probe.resetMarks(); int live = probe.staticThroughChild(); int firstMarks = CallbackBodyProbe.marks;
        int again = probe.staticThroughChild();
        System.out.println("static-init=" + live + ":" + firstMarks + ":" + again + ":" + CallbackBodyProbe.marks);
        new CallbackStaticChild(); System.out.println("static-child=" + CallbackBodyProbe.marks);
        probe.plainStore(probe); int plain = ((CallbackFieldBase) probe).hidden; int afterPlain = CallbackBodyProbe.rhsCalls;
        probe.compoundStore(probe); int compound = ((CallbackFieldBase) probe).hidden; int afterCompound = CallbackBodyProbe.rhsCalls;
        boolean plainNull = false; boolean compoundNull = false;
        try { probe.plainStore(null); } catch (NullPointerException expected) { plainNull = true; }
        int afterPlainNull = CallbackBodyProbe.rhsCalls;
        try { probe.compoundStore(null); } catch (NullPointerException expected) { compoundNull = true; }
        System.out.println("stores=" + plain + ":" + compound + ":" + afterPlain + ":" + afterCompound + ":" + plainNull + ":" + afterPlainNull + ":" + compoundNull + ":" + CallbackBodyProbe.rhsCalls);
        System.out.println("collision=" + probe.collisionAlias());
        System.out.println("conditional-identity=" + (probe.choose(true,label,probe)==label) + ":" + (probe.choose(false,label,probe)==probe) + ":" + (probe.choose(true,null,probe)==null) + ":" + (probe.choose(false,label,null)==null) + ":" + (probe.chooseNull(true,label)==label) + ":" + (probe.chooseNull(false,label)==null));
        boolean conditionalNull=false;
        String conditionalSkipped=probe.chooseLabel(true,null);
        String conditionalCalled=probe.chooseLabel(false,second);
        try { probe.chooseLabel(false,null); } catch (NullPointerException expected) { conditionalNull=true; }
        System.out.println("conditional-lazy=" + (conditionalSkipped==label) + ":" + (conditionalCalled==second.label()) + ":" + conditionalNull);
        System.out.println("conditional-class=" + (CallbackBodyProbe.defaultType(null)==String.class) + ":" + (CallbackBodyProbe.defaultType(Integer.class)==Integer.class) + ":" + (CallbackBodyProbe.defaultType(null)==CallbackBodyProbe.defaultType(null)));
        System.out.println("conditional-units=" + (int)probe.unitChoice(true,'\ud800') + ":" + (int)probe.unitChoice(false,'\ud800') + ":" + (int)probe.unitChoice(true,'\uffff') + ":" + (int)probe.unitChoice(false,'\uffff') + ":" + (int)probe.unitArgument(true,'\ud800') + ":" + (int)probe.unitArgument(false,'\ud800') + ":" + (int)probe.unitArgument(true,'\uffff') + ":" + (int)probe.unitArgument(false,'\uffff') + ":" + (int)probe.unitPair(true,'\ud800','\uffff') + ":" + (int)probe.unitPair(false,'\ud800','\uffff') + ":" + (int)probe.unitPair(true,'\uffff','\ud800') + ":" + (int)probe.unitPair(false,'\uffff','\ud800') + ":" + probe.unitWiden(true,'\ud800') + ":" + probe.unitWiden(false,'\ud800') + ":" + probe.unitWiden(true,'\uffff') + ":" + probe.unitWiden(false,'\uffff'));
        System.out.println("conditional-null-argument=" + (CallbackBodyProbe.nullType()==null));
        java.util.List<String> items = probe.getItems();
        boolean emptyBefore = probe.emptyItems();
        boolean firstAdded = probe.putItem(label);
        int firstCount = probe.countItems();
        boolean containsLabel = probe.hasItem(label);
        boolean missingNull = probe.hasItem(null);
        boolean nullAdded = probe.putItem(null);
        int nullCount = probe.countItems();
        boolean containsNull = probe.hasItem(null);
        boolean firstIdentity = items.get(0) == label;
        boolean listIdentity = probe.getItems() == items;
        probe.clearItems();
        System.out.println("interface-list=" + emptyBefore + ":" + firstAdded + ":" + firstCount + ":" + containsLabel + ":" + missingNull + ":" + nullAdded + ":" + nullCount + ":" + containsNull + ":" + firstIdentity + ":" + listIdentity + ":" + probe.countItems() + ":" + probe.emptyItems());
        CallbackBodyProbe.rhsCalls = 0;
        boolean interfaceNull = false;
        try { CallbackBodyProbe.putOn(null,label); } catch (NullPointerException expected) { interfaceNull = true; }
        int callsAfterNull = CallbackBodyProbe.rhsCalls;
        boolean nextAdded = CallbackBodyProbe.putOn(items,label);
        System.out.println("interface-order=" + interfaceNull + ":" + callsAfterNull + ":" + nextAdded + ":" + CallbackBodyProbe.rhsCalls + ":" + probe.countItems() + ":" + (items.get(0) == label));


    }
}
