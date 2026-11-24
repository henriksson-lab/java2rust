import java.text.*;
import java.util.*;
public class LinuxBootDefaults {
    static String hex(String value) {
        if(value==null)return "<null>";
        StringJoiner out=new StringJoiner(",");
        for(int i=0;i<value.length();i++)out.add(Integer.toHexString(value.charAt(i)));
        return out.toString();
    }
    static void properties(String phase) {
        for(String key:new String[]{"user.language","user.script","user.country","user.variant","user.extensions","user.region",
            "user.language.format","user.script.format","user.country.format","user.variant.format","user.extensions.format",
            "user.language.display","user.script.display","user.country.display","user.variant.display","user.extensions.display","user.timezone"})
            System.out.println("property\t"+phase+"\t"+key+"\t"+hex(System.getProperty(key)));
    }
    static void profile(String label,Locale value) {
        Calendar calendar=Calendar.getInstance(value);
        DecimalFormat number=(DecimalFormat)NumberFormat.getIntegerInstance(value);
        System.out.println("locale\t"+label+"\ttag="+value.toLanguageTag()+"\tkey="+value.toString()
            +"\tlanguage="+hex(value.getLanguage())+"\tscript="+hex(value.getScript())+"\tcountry="+hex(value.getCountry())
            +"\tvariant="+hex(value.getVariant())+"\textensions="+value.getExtensionKeys()+"\tu="+hex(value.getExtension('u'))
            +"\tcalendar="+calendar.getCalendarType()+"\tcalendarZone="+calendar.getTimeZone().getID()
            +"\tzero="+(int)DecimalFormatSymbols.getInstance(value).getZeroDigit()+"\tnegativePrefix="+hex(number.getNegativePrefix()));
    }
    public static void main(String[] args) {
        for(String key:new String[]{"LANG","LC_ALL","LC_CTYPE","TZ"})System.out.println("environment\t"+key+"\t"+hex(System.getenv(key)));
        properties("before");
        Locale generic=Locale.getDefault();
        if(args.length>0&&args[0].equals("lazy")) {
            System.setProperty("user.language.format","fr");System.setProperty("user.country.format","FR");
        }
        Locale format=Locale.getDefault(Locale.Category.FORMAT),display=Locale.getDefault(Locale.Category.DISPLAY);
        System.out.println("identity\tgeneric-format="+(generic==format)+"\tgeneric-display="+(generic==display)
            +"\tformat-display="+(format==display)+"\tgeneric-US="+(generic==Locale.US)+"\tformat-US="+(format==Locale.US)
            +"\tstable-generic="+(generic==Locale.getDefault())+"\tstable-format="+(format==Locale.getDefault(Locale.Category.FORMAT)));
        TimeZone first=TimeZone.getDefault(),second=TimeZone.getDefault();
        System.out.println("zone\tid="+first.getID()+"\traw="+first.getRawOffset()+"\tsavings="+first.getDSTSavings()
            +"\tclass="+first.getClass().getName()+"\tgetter-same="+(first==second)+"\tsame-rules="+first.hasSameRules(second));
        profile("generic",generic);profile("format",format);profile("display",display);
        if(args.length>0&&args[0].equals("lazy")) {
            System.setProperty("user.language.format","sv");System.setProperty("user.country.format","SE");
            System.out.println("late-category-property\tsame="+(format==Locale.getDefault(Locale.Category.FORMAT)));
            profile("format-after-property",Locale.getDefault(Locale.Category.FORMAT));
        }
        properties("after");
    }
}
