package p;
import java.util.stream.Stream;
import java.util.stream.StreamSupport;
public interface Item extends Base {
    Item split(Base source);
    default Stream<Item> stream(long end,Item source) {
        return StreamSupport.stream(new Support.Cursor(0,end,source,this),false);
    }
}
