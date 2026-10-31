use java_charset_runtime::{LookupError, lookup_units};

#[test]
fn every_raw_utf16_unit_in_initial_and_later_name_positions_matches_java() {
    let mut positions = 0;
    for line in include_str!("fixtures/name-grammar.tsv").lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let position: usize = fields[0].parse().unwrap();
        let mut hash = 0xcbf29ce484222325u64;
        let mut counts = [0usize; 3];
        for unit in 0..=65535 {
            let mut name: Vec<u16> = if position == 0 {
                Vec::new()
            } else {
                "java-charset-probe-".encode_utf16().collect()
            };
            name.push(unit as u16);
            let result = match lookup_units(&name) {
                Err(LookupError::IllegalName) => 0,
                Err(LookupError::UnsupportedName) => 1,
                Ok(_) => 2,
            };
            counts[result] += 1;
            hash = (hash ^ result as u64).wrapping_mul(0x100000001b3);
        }
        for i in 0..3 {
            assert_eq!(counts[i].to_string(), fields[i + 1]);
        }
        assert_eq!(format!("{hash:016x}"), fields[4], "position {position}");
        positions += 1;
    }
    assert_eq!(positions, 2);
}
