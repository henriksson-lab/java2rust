import java.util.ArrayList;
public class CliStringOwnedBoundaryProbe {
    boolean cut;
    String last;
    void sink(String value) {last=value;}
    void stagedSelfCondition(String token) {sink(cut ? token.substring(1) : token);}
    void liveForward(String token,int pos) {
        sink(token);
        String head=pos == -1 ? token : token.substring(0,pos);
        sink(head);
        sink(token);
    }
    static ArrayList<String> liveStored(String token,int pos) {
        ArrayList<String> values=new ArrayList<>();
        String head=pos == -1 ? token : token.substring(0,pos);
        values.add(head);
        values.add(token);
        return values;
    }
    static void require(boolean value) {if(!value)throw new AssertionError();}
    public static void main(String[] args) {
        CliStringOwnedBoundaryProbe probe=new CliStringOwnedBoundaryProbe();
        String original=new String("-tail");
        probe.cut=false;probe.stagedSelfCondition(original);require(probe.last==original);
        probe.cut=true;probe.stagedSelfCondition(original);require(probe.last.equals("tail"));
        probe.liveForward(original,-1);require(probe.last==original);
        require(liveStored(original,-1).get(1)==original);
        require(liveStored(original,1).get(0).equals("-"));
        System.out.println(0);
    }
}
