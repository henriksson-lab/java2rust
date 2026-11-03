import java.util.ArrayList;
import java.util.Collection;
import java.util.HashSet;
import java.util.List;
import java.util.Iterator;
public class SetCopyAliasProbe {
    static Collection<String> make(){List<String> input=new ArrayList<>();input.add("x");return new HashSet<String>(input);}
    public static void main(String[] args){
        Collection<String> values=make();Collection<String> alias=values;
        if(alias.add("x")||values.size()!=1)throw new AssertionError(1);
        if(!alias.add("y")||values.size()!=2)throw new AssertionError(2);
        if(!values.remove("x")||alias.size()!=1)throw new AssertionError(3);
        if(!alias.add(null)||values.add(null)||values.size()!=2)throw new AssertionError(4);
        Iterator<String> cursor=values.iterator();cursor.next();cursor.remove();
        if(alias.size()!=1)throw new AssertionError(5);
        alias.clear();if(!values.isEmpty())throw new AssertionError(6);
        System.out.println("0");
    }
}
