mod probe {
    use translated::{Dimension, JavaCodeUnit, JavaException, Location, Position};

    fn scalar(symbol: JavaCodeUnit) -> char {
        char::from_u32(u32::from(symbol.as_u16())).expect("scalar symbol")
    }

    fn failure<T>(label: &str, result: Result<T, JavaException>) {
        let error = result.err().expect("Java operation must fail");
        let message = error
            .message()
            .scalar_string()
            .expect("scalar error message");
        println!("{label}={}|{message}", error.get_class().get_name());
    }

    pub fn run() {
        for value in [
            Dimension::DONTCARE,
            Dimension::TRUE,
            Dimension::FALSE,
            Dimension::P,
            Dimension::L,
            Dimension::A,
        ] {
            let symbol = Dimension::to_dimension_symbol(value).expect("dimension symbol");
            let round_trip = Dimension::to_dimension_value(symbol).expect("dimension value");
            println!("dimension={value}|{}|{round_trip}", scalar(symbol));
        }
        for symbol in ['f', 't', 'F', 'T', '*', '0', '1', '2'] {
            let value = Dimension::to_dimension_value(JavaCodeUnit(symbol as u16))
                .expect("parsed dimension");
            println!("parse={symbol}|{value}");
        }
        for value in [
            Location::NONE,
            Location::INTERIOR,
            Location::BOUNDARY,
            Location::EXTERIOR,
        ] {
            let symbol = Location::to_location_symbol(value).expect("location symbol");
            println!("location={value}|{}", scalar(symbol));
        }
        for value in [Position::ON, Position::LEFT, Position::RIGHT, -8, 41] {
            println!("opposite={value}|{}", Position::opposite(value));
        }
        failure("bad-dimension-value", Dimension::to_dimension_symbol(-4));
        failure(
            "bad-dimension-symbol",
            Dimension::to_dimension_value(JavaCodeUnit('x' as u16)),
        );
        failure(
            "non-ascii-symbol",
            Dimension::to_dimension_value(JavaCodeUnit(0x0131)),
        );
        failure("bad-location-value", Location::to_location_symbol(3));
    }
}

fn main() {
    probe::run();
}
