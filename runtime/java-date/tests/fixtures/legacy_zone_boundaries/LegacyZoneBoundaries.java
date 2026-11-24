import java.lang.reflect.*;
import java.time.*;
import java.util.*;

public class LegacyZoneBoundaries {
    static final Class<?> Z;
    static {
        try { Z = Class.forName("sun.util.calendar.ZoneInfo"); }
        catch (Exception e) { throw new ExceptionInInitializerError(e); }
    }
    static Object field(Object value, String name) throws Exception {
        Field field = Z.getDeclaredField(name); field.setAccessible(true); return field.get(value);
    }
    static long civil(int y, int m, int d, int h, int min) {
        return LocalDateTime.of(y,m,d,h,min).toInstant(ZoneOffset.UTC).toEpochMilli();
    }
    static void query(String label, TimeZone zone, int mode, long millis) throws Exception {
        String[] methods = {"getOffsets", "getOffsetsByStandard", "getOffsetsByWall"};
        int[] offsets = new int[2];
        int total = (int)Z.getMethod(methods[mode], long.class, int[].class).invoke(zone,millis,offsets);
        if (total != offsets[0]+offsets[1]) throw new AssertionError("offset sum");
        System.out.println("query\t"+label+"\t"+zone.getID()+"\t"+mode+"\t"+millis+"\t"+offsets[0]+"\t"+offsets[1]+"\t"+total);
    }
    static void allModes(String label,TimeZone zone,long millis)throws Exception {
        for(int mode=0;mode<3;mode++) query(label,zone,mode,millis);
    }
    static void tableEnds(String id)throws Exception {
        TimeZone zone=TimeZone.getTimeZone(id);
        long[] transitions=(long[])field(zone,"transitions");
        int[] offsets=(int[])field(zone,"offsets");
        System.out.println("profile\t"+id+"\traw="+field(zone,"rawOffset")+"\tdiff="+field(zone,"rawOffsetDiff")+"\tdst="+field(zone,"dstSavings")+"\ttail="+Arrays.toString((int[])field(zone,"simpleTimeZoneParams"))+"\ttransitions="+(transitions==null?0:transitions.length));
        if(transitions==null)return;
        for(int index:new int[]{0,transitions.length-1}){
            long packed=transitions[index],utc=packed>>12;
            int total=offsets[(int)(packed&15)],di=(int)((packed>>>4)&15),dst=di==0?0:offsets[di];
            for(int mode=0;mode<3;mode++){
                long key=utc+(mode==0?0:mode==1?total-dst:total);
                System.out.println("key\t"+id+"\t"+(index==0?"first":"last")+"\t"+mode+"\t"+key+"\tpacked="+packed);
                for(int delta:new int[]{-1,0,1})query((index==0?"first":"last")+(delta<0?"-1":delta>0?"+1":"=0"),zone,mode,key+delta);
            }
        }
    }
    static void tail(String id)throws Exception {
        TimeZone zone=TimeZone.getTimeZone(id);
        long start=civil(2100,1,1,0,0),end=civil(2101,1,1,0,0),day=86400000L;
        allModes("2100-January",zone,start);allModes("2100-July",zone,civil(2100,7,1,0,0));
        for(long before=start;before<end;before+=day){
            long after=Math.min(before+day,end);
            int old=zone.getOffset(before),next=zone.getOffset(after);
            if(old==next)continue;
            long lo=before,hi=after;
            while(hi-lo>1){long mid=lo+(hi-lo)/2;if(zone.getOffset(mid)==old)lo=mid;else hi=mid;}
            long instant=hi;
            System.out.println("tail-transition\t"+id+"\tutc="+instant+"\told="+old+"\tnew="+next);
            for(long key:new long[]{instant,instant+zone.getRawOffset(),instant+old,instant+next})
                for(int delta:new int[]{-1,0,1})allModes("tail-edge",zone,key+delta);
        }
    }
    static int ruleKind(int day,int dow){return dow==0?1:dow>0?2:day>0?3:4;}
    public static void main(String[]args)throws Exception {
        Set<String> ids=Set.of(TimeZone.getAvailableIDs());
        TreeMap<String,List<String>> shapes=new TreeMap<>();
        for(String id:new TreeSet<>(ids)){
            TimeZone z=TimeZone.getTimeZone(id);int[] p=(int[])field(z,"simpleTimeZoneParams");
            if(p!=null){String shape=p[4]+","+p[9]+","+ruleKind(p[1],p[2])+","+ruleKind(p[6],p[7]);shapes.computeIfAbsent(shape,x->new ArrayList<>()).add(id);}
        }
        for(var entry:shapes.entrySet())System.out.println("shape\t"+entry.getKey()+"\t"+entry.getValue().size()+"\t"+String.join(",",entry.getValue()));
        for(String id:new String[]{"America/New_York","Asia/Shanghai","Australia/Lord_Howe","Pacific/Auckland","Europe/London","EST"})tableEnds(id);
        for(String id:new String[]{"Asia/Beirut","Asia/Jerusalem","America/New_York","CET","Pacific/Auckland","Australia/Sydney","Europe/London","America/Santiago","Australia/Lord_Howe"})tail(id);
        TimeZone fixed=TimeZone.getTimeZone("EST");
        for(int year:new int[]{1800,2021,2100})for(int month:new int[]{1,7})allModes("fixed-EST",fixed,civil(year,month,1,0,0));
        TimeZone ny=TimeZone.getTimeZone("America/New_York");
        allModes("table-gap-midpoint",ny,civil(2021,3,14,2,30));
        allModes("table-fold-midpoint",ny,civil(2021,11,7,1,30));
        // Diagnostic only: immutable exported profiles all have rawOffsetDiff0.
        ny.setRawOffset(ny.getRawOffset()+900000);
        System.out.println("mutated-diagnostic\t"+ny.getID()+"\traw="+field(ny,"rawOffset")+"\tdiff="+field(ny,"rawOffsetDiff"));
        allModes("mutated-rawdiff-diagnostic",ny,civil(2100,7,1,0,0));
    }
}
