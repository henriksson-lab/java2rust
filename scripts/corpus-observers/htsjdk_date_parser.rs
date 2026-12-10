use std::sync::Arc;
use translated::{DateParser, DateParser_InvalidDateException, JavaException, JavaString};

fn message(exception: &JavaException) -> String {
    exception
        .get_message()
        .map(|message| String::from_utf16(message.units()).unwrap())
        .unwrap_or_else(|| "null".to_owned())
}

fn main() {
    let inputs = [
        Some(""),
        Some("1970"),
        Some("1970-01"),
        Some("1970-01-01"),
        Some("1970-01-01T00:00Z"),
        Some("1970-01-01T05:30+05:30"),
        Some("1970-01-01T05:30+0530"),
        Some("1969-12-31T23:59:59.987Z"),
        Some("2000-02-29T23:59:59.7-0030"),
        Some("1900-02-29"),
        Some("1582-10-10"),
        Some("2001-02-03T04:05:06.0019Z"),
        Some("2001-02-03T04:05:06.Z"),
        Some("2001-02-03T04:05:"),
        Some("2001-02-03T04:05x"),
        Some("2001-02-03T04:05+"),
        Some("invalid"),
        Some("2001-02/03"),
        None,
    ];
    for (index, input) in inputs.into_iter().enumerate() {
        let observed = DateParser::parse(input.map(JavaString::from)).and_then(|date| {
            let time = date.get_time();
            let iso: Option<JavaString> = DateParser::get_iso_date(date.into())?.into();
            Ok((
                time,
                iso.map(|value| String::from_utf16(value.units()).unwrap())
                    .unwrap_or_else(|| "null".to_owned()),
            ))
        });
        match observed {
            Ok((millis, iso)) => println!("accepted={index}|{millis}|{iso}"),
            Err(exception) => println!(
                "rejected={index}|{}|{}|{}",
                exception.get_class().get_name(),
                message(&exception),
                exception.get_cause().is_none()
            ),
        }
    }

    let cause = JavaException::new("IllegalStateException", "cause");
    let wrapped: JavaException = Arc::new(DateParser_InvalidDateException::new_string_throwable(
        JavaString::from("wrapper").into(),
        cause.clone().into(),
    ))
    .into();
    let retained = wrapped.get_cause();
    println!(
        "cause={}|{}",
        message(&wrapped),
        retained.as_ref() == Some(&cause)
    );
}
