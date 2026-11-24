import java.text.*;
import java.util.*;
public class CalendarProfileEdges extends CalendarProfiles {
    static String numericOnly(Locale locale, String year, int zero) {
        DateFormatSymbols symbols = DateFormatSymbols.getInstance(locale);
        return symbols.getShortWeekdays()[2] + " " + symbols.getShortMonths()[0] + " "
            + digits("01", zero) + " " + digits("00:00:00", zero) + " UTC " + digits(year, zero);
    }
    public static void main(String[] args) {
        Locale japanese = Locale.forLanguageTag("ja-JP-u-ca-japanese");
        for (int zero : new int[]{'0', 0x0660, 0x0966, 0x0e50, 0xff10}) {
            parse("numeric-fields-only-" + Integer.toHexString(zero), japanese, numericOnly(japanese, "6", zero));
        }
        for (String year : new String[]{"元", "元年", "+1", "\u22121", "x", "", "1garbage", "-500"}) {
            parse("japanese-year-" + units(year), japanese, input(japanese, year));
        }
        parse("gregorian-1518", Locale.US, input(Locale.US, "1518"));
        parse("japanese-supplementary-year", japanese, input(japanese, "\ud835\udfde"));
    }
}
