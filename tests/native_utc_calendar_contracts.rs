mod common;

#[test]
fn utc_calendar_preserves_aliases_date_snapshots_and_checked_null_ingress() {
    let source = r#"
import java.util.Calendar;
import java.util.Date;
import java.util.GregorianCalendar;
import java.util.TimeZone;

public class CalendarBoundary {
    public static Calendar create() {
        Calendar calendar = new GregorianCalendar(TimeZone.getTimeZone("UTC"));
        calendar.clear();
        return calendar;
    }
    public static Date read(Calendar calendar) {
        return calendar.getTime();
    }
    public static void write(Calendar calendar, Date date) {
        calendar.setTime(date);
    }
    public static void advance(Calendar calendar, int minutes) {
        calendar.add(Calendar.MINUTE, minutes);
    }
    public static int year(Calendar calendar) {
        return calendar.get(Calendar.YEAR);
    }
    public static void setYear(Calendar calendar, int year) {
        calendar.set(Calendar.YEAR, year);
    }

    public static Calendar retain(Calendar calendar) {
        Calendar alias = calendar;
        return alias;
    }
    public static boolean same(Calendar first, Calendar second) {
        return first == second;
    }

    public static Calendar inTry(String year, boolean early) {
        Calendar calendar = create();
        try {
            if (early) return calendar;
            calendar.set(Calendar.YEAR, Integer.parseInt(year));
        } catch (NumberFormatException error) {
            throw error;
        }
        return calendar;
    }
}
"#;
    let probe = r#"
use translated::{CalendarBoundary, JavaString, JavaUtilDate};

fn main() {
    let mut calendar = CalendarBoundary::create();
    assert_eq!(CalendarBoundary::year(&mut calendar), 1970);
    for (input, early, expected_year) in [("ignored", true, 1970), ("2024", false, 2024)] {
        let mut result = CalendarBoundary::in_try(&JavaString::from(input), early).unwrap();
        assert_eq!(CalendarBoundary::year(&mut result), expected_year);
    }
    let error = CalendarBoundary::in_try(&JavaString::from("bad"), false).err().unwrap();
    assert!(error.is_instance(&["java.lang.NumberFormatException"]));
    CalendarBoundary::set_year(&mut calendar, 1984);
    assert_eq!(CalendarBoundary::year(&mut calendar), 1984);

    let input = JavaUtilDate::new(-1234);
    CalendarBoundary::write(&mut calendar, Some(input.clone())).unwrap();
    input.set_time(1);
    let mut alias = CalendarBoundary::retain(calendar.clone());
    assert!(CalendarBoundary::same(calendar.clone(), alias.clone()));
    assert!(!CalendarBoundary::same(calendar.clone(), CalendarBoundary::create()));
    let first = CalendarBoundary::read(&mut alias);
    let second = CalendarBoundary::read(&mut calendar);
    println!(
        "snapshot|{}|{}|{}",
        first.get_time(),
        second.get_time(),
        first.same_reference(&second)
    );

    first.set_time(2);
    CalendarBoundary::advance(&mut alias, 10);
    println!(
        "alias|{}|{}|{}",
        CalendarBoundary::read(&mut calendar).get_time(),
        first.get_time(),
        second.get_time()
    );

    let error = CalendarBoundary::write(&mut calendar, None).unwrap_err();
    let message = error.get_message().unwrap();
    println!(
        "null|{}|{}|{}",
        error.get_class().get_name(),
        String::from_utf16(message.units()).unwrap(),
        CalendarBoundary::read(&mut calendar).get_time()
    );
}
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_utc_calendar_boundary",
        &[new_java2rust::BatchSource::new(
            "CalendarBoundary.java",
            source,
        )],
        probe,
    );
    assert_eq!(
        observed.stdout,
        concat!(
            "snapshot|-1234|-1234|false\n",
            "alias|598766|2|-1234\n",
            "null|java.lang.NullPointerException|date must not be null|598766\n",
        )
    );
    assert!(observed.stderr.is_empty(), "{}", observed.stderr);
}
