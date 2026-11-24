import java.util.*;
public class DateZoneNameOracle {
    static void emit(String id) {
        TimeZone zone=TimeZone.getTimeZone(id);
        System.out.println("name|"+id+"|"+zone.getID()+"|"+zone.getRawOffset()+"|"+zone.getDSTSavings()
            +"|"+zone.getDisplayName(false,TimeZone.SHORT,Locale.US)
            +"|"+zone.getDisplayName(true,TimeZone.SHORT,Locale.US));
    }
    public static void main(String[] args) {
        for(int hour=1;hour<=12;hour++)emit("Etc/GMT+"+hour);
        for(int hour=1;hour<=14;hour++)emit("Etc/GMT-"+hour);
        for(String id:new String[]{"Etc/GMT+0","Etc/GMT-0","Etc/GMT0","GMT0","Etc/GMT","GMT","UTC"})emit(id);
        for(String id:new String[]{"Etc/GMT+1","Etc/GMT-14"}) {
            TimeZone.setDefault(TimeZone.getTimeZone(id));
            System.out.println("date|"+id+"|"+new Date(0));
        }
        for(int raw:new int[]{0,999,-999,59999,-59999,3661000,-3661000}) {
            TimeZone zone=new SimpleTimeZone(raw,"Probe");
            System.out.println("seconds|"+raw+"|"+zone.getDisplayName(false,TimeZone.SHORT,Locale.US));
        }
    }
}
