package concatprobe;
public class ConcatOracle {
    public static void main(String[] args) {
        System.out.println("message=" + ConcatProbe.message());
        System.out.println("local=" + ConcatProbe.local(" a "));
        System.out.println("null=" + ConcatProbe.nullable());
        String units = ConcatProbe.utf16("\ud800\u0000\udfff");
        StringBuilder encoded = new StringBuilder();
        for (int i=0;i<units.length();i++) { if(i>0) encoded.append(','); encoded.append((int)units.charAt(i)); }
        System.out.println("utf16=" + encoded);
        System.out.println("fresh=" + ConcatProbe.fresh("value"));
        System.out.println("empty=" + ConcatProbe.fresh(""));
        System.out.println("constant=" + ConcatProbe.constant());
        System.out.println("order=" + ConcatProbe.sequence());
        System.out.println("exception=" + ConcatProbe.exceptionOrder());
    }
}
