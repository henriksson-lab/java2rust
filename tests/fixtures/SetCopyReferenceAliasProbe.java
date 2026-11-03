import java.util.ArrayList;
import java.util.Collection;
import java.util.HashSet;
import java.util.List;
public class SetCopyReferenceAliasProbe {
    static final class Item {int value;Item(int v){value=v;}}
    static Collection<Item> copy(List<Item> input){return new HashSet<Item>(input);}
    public static void main(String[] args){
        Item a=new Item(1),b=new Item(1);List<Item> input=new ArrayList<>();input.add(a);input.add(b);
        Collection<Item> values=copy(input);Collection<Item> alias=values;
        if(alias.add(a)||values.size()!=2)throw new AssertionError(1);
        if(!alias.add(null)||values.add(null)||values.size()!=3)throw new AssertionError(2);
        a.value=7;boolean observed=false;for(Item item:alias)if(item==a)observed=item.value==7;
        if(!observed||input.size()!=2)throw new AssertionError(3);
        if(!values.remove(b)||alias.size()!=2)throw new AssertionError(4);
        alias.clear();if(!values.isEmpty()||input.size()!=2)throw new AssertionError(5);
        System.out.println("0");
    }
}
