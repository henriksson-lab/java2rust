package sweep.inherited;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Iterator;
import java.util.List;

abstract class ArrayCallParent {
    int order;
    int first() { order = order * 10 + 1; return 1; }
    int last() { order = order * 10 + 2; return 2; }
    abstract String[] produce(int first, String[] input, int last);
    List<String> parse(String[] input) {
        return Arrays.asList(produce(first(), input == null ? new String[0] : input, last()));
    }
}

class CopyArrayCall extends ArrayCallParent {
    static final String[] EMPTY = {};
    final List<String> tokens = new ArrayList<>();
    String[] seen;
    String[] produced;
    String[] produce(int first, String[] input, int last) {
        if (order != 12 || first != 1 || last != 2) throw new IllegalStateException("order");
        seen = input;
        tokens.clear();
        for (String value : input) tokens.add(value);
        produced = tokens.toArray(EMPTY);
        return produced;
    }
}

class PassArrayCall extends ArrayCallParent {
    String[] seen;
    String[] produce(int first, String[] input, int last) {
        if (order != 12 || first != 1 || last != 2) throw new IllegalStateException("order");
        seen = input;
        return input;
    }
}

class BorrowArrayCall extends ArrayCallParent {
    final List<String> tokens = new ArrayList<>();
    String[] produce(int first, String[] input, int last) {
        if (order != 12 || first != 1 || last != 2) throw new IllegalStateException("order");
        for (int i = 0; i < input.length; i++) tokens.add(input[i]);
        return tokens.toArray(CopyArrayCall.EMPTY);
    }
}

public class InheritedArrayCallProbe {
    public static int run() {
        String word = new String("word");
        String[] input = new String[] {word, null};
        BorrowArrayCall borrow = new BorrowArrayCall();
        List<String> borrowedCopy = borrow.parse(input);
        if (borrowedCopy.size() != 2 || borrowedCopy.get(0) != word || borrowedCopy.get(1) != null) return 9;
        BorrowArrayCall nullBorrow = new BorrowArrayCall();
        if (nullBorrow.parse(null).size() != 0) return 10;
        CopyArrayCall copy = new CopyArrayCall();
        List<String> copied = copy.parse(input);
        if (copy.seen != input || copy.produced == input || copied.get(0) != word || copied.get(1) != null) return 1;
        Iterator<String> iterator = copied.iterator();
        copy.produced[0] = "changed";
        if (iterator.next() != copy.produced[0] || copied.get(0) != copy.produced[0] || input[0] != word) return 2;
        copied.set(1, word);
        if (copy.produced[1] != word || input[1] != null) return 3;
        CopyArrayCall emptyCopy = new CopyArrayCall();
        List<String> empty = emptyCopy.parse(null);
        if (empty.size() != 0 || emptyCopy.seen == null || emptyCopy.produced != CopyArrayCall.EMPTY) return 4;
        PassArrayCall pass = new PassArrayCall();
        List<String> backed = pass.parse(input);
        if (pass.seen != input) return 5;
        Iterator<String> live = backed.iterator();
        input[0] = "live";
        if (live.next() != input[0] || backed.get(0) != input[0]) return 6;
        backed.set(1, word);
        if (input[1] != word) return 7;
        PassArrayCall nullPass = new PassArrayCall();
        List<String> fresh = nullPass.parse(null);
        if (fresh.size() != 0 || nullPass.seen == null) return 8;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
