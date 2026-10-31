
// Real reader implementing CharSequence unit/length operations; matching and
// search use the production kernel above. Expectations come only from the JVM.
struct ContractReader {
    units: Vec<u16>, region_end: usize, trace: std::cell::RefCell<String>,
    fail_length: bool, fail_read: Option<usize>,
}
impl JavaRegexInput for ContractReader {
    type Error = &'static str;
    fn len(&self) -> usize { self.region_end }
    fn source_len(&self) -> Result<usize, Self::Error> {
        self.trace.borrow_mut().push('L');
        if self.fail_length { Err("IllegalStateException:length failed") } else { Ok(self.units.len()) }
    }
    fn unit_at(&self, index: usize) -> Result<u16, Self::Error> {
        self.trace.borrow_mut().push_str(&format!("C{index}"));
        if self.fail_read == Some(index) { Err("IllegalStateException:read failed") } else { Ok(self.units[index]) }
    }
}
fn contract_result(pattern: &str, reader: &ContractReader, full: bool) -> String {
    match java_regex_first_match_reader(&pattern.encode_utf16().collect::<Vec<_>>(), reader, full, 0) {
        Ok(Some((matched, _))) => format!("true:{},{}", matched.start, matched.end),
        Ok(None) => "false:-".into(),
        Err(message) => message.into(),
    }
}
fn contract_live(tag: &str, pattern: &str, initial: &[u16], current: &[u16], fail_length: bool,
                 fail_read: Option<usize>, full: bool) {
    let reader = ContractReader {units: current.to_vec(), region_end: initial.len(),
        trace: std::cell::RefCell::new("L".into()), fail_length, fail_read};
    let result = contract_result(pattern, &reader, full);
    println!("{tag}={result}:{}", reader.trace.borrow());
}
fn read_contract_observations() {
    let patterns = [r#"."#, r#"(.)"#, r#"a"#, r#"ab"#, r#"abc"#, r#"abcd"#, r#"a😀b"#, r#"😀ab"#, r#"[a]"#, r#"[a-z]"#, r#"[^a]"#, r#"\d"#, r#"\D"#, r#"\w"#, r#"\W"#, r#"\s"#, r#"\S"#, r#"\ud83d"#, r#"\x{1f600}"#, r#"[\ud83d]"#, r#"[\x{1f600}]"#, r#"a|."#, r#"a?"#, r#"a+"#, r#".*"#, r#".."#, r#"^."#, r#".$"#, r#"[a-z]+"#, r#"(a)+"#, r#"(a|b)+"#, r#"(a?)+"#, r#"(a|b){2}"#, r#"(a|b){1}"#, r#"(a|b){0}"#, r#"(a|b){0,1}"#, r#"(a|b)*c"#, r#"(a?){2}b"#, r#"((a|b)+)c"#, r#"a(a|b)+c"#, r#"a[\ud83d]"#, r#"[\ud800-\ue000]"#, r#"[\ue000-\uffff]"#, r#"\ud83d."#, r#".\ud83d"#, r#"abab"#, r#"aaaa"#, r#"abcdz"#, r#"abcd.*z"#, r#"a😀bc"#, r#"😀abc"#, r#"abcd|a"#, r#"((a|b)+)cde"#, r#"(a|b){1}cde"#, r#"(a|b){0}cde"#, r#"(a|b){0,1}cde"#, r#"abcd{1}"#, r#"abc{1}d"#, r#"((a|b)+){1}c"#, r#"((a|b)+)?c"#, r#"(?:a|b)+c"#];
    let texts: Vec<Vec<u16>> = vec![vec![55357, 56832], vec![55357], vec![97], vec![98, 97], vec![], vec![97, 98, 99], vec![97, 98, 99, 100], vec![97, 55357, 56832, 98], vec![120, 97, 98, 97, 98], vec![97, 97, 97, 97, 97], vec![97, 98, 99, 100, 97, 98, 99, 100, 122], vec![97, 98, 99, 100, 113, 122], vec![97, 55357, 56832, 98, 99], vec![55357, 56832, 97, 98, 99]];
    for (p, pattern) in patterns.iter().enumerate() { for (t, text) in texts.iter().enumerate() {
        for full in [false, true] {
            let reader = ContractReader {units: text.clone(), region_end: text.len(),
                trace: std::cell::RefCell::new("L".into()), fail_length: false, fail_read: None};
            let result = contract_result(pattern, &reader, full);
            println!("{p}:{t}:{full}={result}:{}", reader.trace.borrow());
        }
    }}
    for (p, pattern) in [".", ".*", ".+", ".{0,2}", ".{1,2}", "[^a]*", "(.)*", "(.)+"].iter().enumerate() {
        contract_live(&format!("growth:{p}"), pattern, &[0xd83d], &[0xd83d, 0xde00], false, None, false);
    }
    let pair = [0xd83d, 0xde00];
    contract_live("length-error", ".", &pair, &pair, true, None, false);
    contract_live("bmp-no-length", "a", &pair, &pair, true, None, false);
    contract_live("bmp-selected-read", "a", &pair, &pair, false, Some(1), false);
    contract_live("bmp-unselected-read", "a", &pair, &pair, false, Some(1), true);
    let text = [0x61, 0x62, 0x63, 0x64];
    contract_live("reverse-selected-read", "abcd", &text, &text, false, Some(0), false);
    contract_live("reverse-no-length", "abcd", &text, &text, true, None, false);
}
