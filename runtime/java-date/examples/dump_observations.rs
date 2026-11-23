//! Diagnostic wire dump for comparing the decoder with the original exporter.
//! No date parser or timezone-name selection is performed.
use java_date_runtime::{DateData, SymbolKind};
use std::io::{self, Write};

fn integer(out: &mut impl Write, value: usize) -> io::Result<()> {
    out.write_all(&(u32::try_from(value).unwrap()).to_be_bytes())
}
fn text(out: &mut impl Write, value: &[u16]) -> io::Result<()> {
    integer(out, value.len())?;
    for unit in value { out.write_all(&unit.to_be_bytes())?; }
    Ok(())
}
fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let data = DateData::bundled();
    integer(&mut out, data.locales().len())?;
    for profile in data.locales() {
        text(&mut out, &profile.tag().encode_utf16().collect::<Vec<_>>())?;
        text(&mut out, &profile.java_locale_key().encode_utf16().collect::<Vec<_>>())?;
        text(&mut out, &profile.calendar_kind().encode_utf16().collect::<Vec<_>>())?;
        out.write_all(&profile.zero_digit().to_be_bytes())?;
        for kind in [SymbolKind::Months, SymbolKind::ShortMonths, SymbolKind::Weekdays,
                SymbolKind::ShortWeekdays, SymbolKind::Eras, SymbolKind::AmPm] {
            integer(&mut out, profile.symbols(kind).len())?;
            for value in profile.symbols(kind) { text(&mut out, value)?; }
        }
        integer(&mut out, profile.zone_rows().len())?;
        for row in profile.zone_rows() {
            integer(&mut out, row.fields().len())?;
            for value in row.fields() { text(&mut out, value)?; }
        }
    }
    out.flush()
}
