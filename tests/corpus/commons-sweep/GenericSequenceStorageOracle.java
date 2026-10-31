public class GenericSequenceStorageOracle {
    public static void main(String[] args) {
        int[] token = {1};
        GenericSequenceStorage.Sequence<int[]> sequence = GenericSequenceStorage.create(token);
        System.out.println(sequence.token == token);
        token[0] = 7;
        System.out.println(sequence.token[0]);
        GenericSequenceStorage.Holder holder = new GenericSequenceStorage.Holder(sequence);
        System.out.println(holder.exposed == sequence);
        System.out.println(holder.read() == sequence);
        System.out.println(GenericSequenceStorage.eraseReturn(sequence) == sequence);
        System.out.println(GenericSequenceStorage.eraseLocal(sequence) == sequence);
        System.out.println(GenericSequenceStorage.eraseCall(sequence) == sequence);
        GenericSequenceStorage.publish(sequence);
        System.out.println(GenericSequenceStorage.GLOBAL.find());
        System.out.println(sequence.reads > 0);
        sequence.value = "b";
        System.out.println(GenericSequenceStorage.GLOBAL.group());
        GenericSequenceStorage.Leaf leaf = new GenericSequenceStorage.Leaf();
        GenericSequenceStorage.Sequence<GenericSequenceStorage.Leaf> other = GenericSequenceStorage.createLeaf(leaf);
        System.out.println(other.token == leaf);
        leaf.next();
        System.out.println(other.token.value);
    }
}
