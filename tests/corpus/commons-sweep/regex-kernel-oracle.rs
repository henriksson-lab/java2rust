
fn units(value: &[u16]) -> String { value.iter().map(|unit| format!("{unit:04x}")).collect() }
fn utf16_matrix() {
 let inputs: Vec<Vec<u16>> = vec![vec![0x61,0xd83d,0xde00,0x62],vec![0xd83d,0xde00],vec![0x61,0xd83d,0x62],vec![0x61,0xde00,0x62],vec![0x61,0x0a,0x62],vec![0x61,0x0a]];
 let patterns: Vec<Vec<u16>> = vec![vec![0x2e],vec![],vec![0xd83d],vec![0xde00],vec![0x5b,0xd83d,0x5d],vec![0x5b,0xde00,0x5d],vec![0xd83d,0xde00],vec![0x28,0x2e,0x29],vec![0x2e,0x2a,0x24],vec![0x5e,0x2e,0x2a,0x24],"\\x{1F600}".encode_utf16().collect(), "\\uD83D\\uDE00".encode_utf16().collect(), "\\uD83D".encode_utf16().collect(), "\\uDE00".encode_utf16().collect(), "[\\uD83D\\uDE00]".encode_utf16().collect()];
 for (p, pattern) in patterns.iter().enumerate() {for (i,input) in inputs.iter().enumerate() {
  let mut from=0; let mut count=0;
  while let Some((matched,_))=java_regex_first_match_units(pattern,input,false,from) {
   count+=1;assert!(count<=32,"nonterminating search");
   println!("{p}:{i}:{count}={},{},{}",matched.start,matched.end,units(&input[matched.start..matched.end]));
   from=matched.end+usize::from(matched.start==matched.end);
  }
  println!("{p}:{i}:end={count}");
  if input.len()>1 {
   if let Some((matched,_))=java_regex_first_match_units(pattern,input,false,1) {
    println!("{p}:{i}:from1={},{},{}",matched.start,matched.end,units(&input[matched.start..matched.end]));
   } else { println!("{p}:{i}:from1=none"); }
  }
 }}
}

fn inventory_decode(value: &str) -> Vec<u16> {
    let mut chars=value.chars();let mut out=String::new();
    while let Some(ch)=chars.next() {
        if ch=='\\' {let escaped=chars.next().unwrap();out.push(match escaped {'n'=>'\n','r'=>'\r','t'=>'\t',value=>value});}
        else {out.push(ch);}
    }
    out.encode_utf16().collect()
}
fn unhex(value: &str) -> Vec<u16> {
    value.as_bytes().chunks_exact(4).map(|part| u16::from_str_radix(std::str::from_utf8(part).unwrap(),16).unwrap()).collect()
}
fn main() {
 let arguments=std::env::args().collect::<Vec<_>>();
 if arguments.len()==1 {utf16_matrix();return;}
 if arguments.len()==2 && arguments[1]=="--read-contract" {read_contract_observations();return;}
 if arguments.len()==2 && arguments[1]=="--live-reader" {reader_observations();return;}
 let inventory=std::fs::read_to_string(&arguments[1]).unwrap();
 let input_rows=std::fs::read_to_string(&arguments[2]).unwrap();
 let inputs=input_rows.lines().map(|line|unhex(line.split_once('\t').unwrap().1)).collect::<Vec<_>>();
 for (p,row) in inventory.lines().enumerate().skip(1) {
  let fields=row.splitn(3,'\t').collect::<Vec<_>>();assert_eq!(fields[1],"0","Resource inventory changed flags; implement and audit the actual flag contract");
  let pattern=inventory_decode(fields[2]);
  assert!(java_regex_parse_units(&pattern).is_some(),"Resource pattern cannot be parsed: {:?}",fields[2]);
  for (i,input) in inputs.iter().enumerate() {
   if let Some((matched,_))=java_regex_first_match_units(&pattern,input,false,0) {
    println!("{p}:{i}:find={},{},{}",matched.start,matched.end,units(&input[matched.start..matched.end]));
    for (g,group) in matched.groups.iter().enumerate() {
     if let Some((start,end))=group {println!("{p}:{i}:group{}={start},{end},{}",g+1,units(&input[*start..*end]));}
     else {println!("{p}:{i}:group{}=null",g+1);}
    }
   } else {println!("{p}:{i}:find=none");}
   println!("{p}:{i}:matches={}",java_regex_first_match_units(&pattern,input,true,0).is_some());
  }
 }
}

#[derive(Debug)]
struct ReaderFailure(usize);
struct ReaderSequence {
    units: std::cell::RefCell<Vec<u16>>,
    fail_at: usize,
    change_on_read: std::cell::Cell<bool>,
}
impl ReaderSequence {
    fn new(value: &str, fail_at: usize) -> Self {
        Self {units: std::cell::RefCell::new(value.encode_utf16().collect()), fail_at, change_on_read: std::cell::Cell::new(false)}
    }
}
struct LiveReader<'a> { source: &'a ReaderSequence, region_end: usize }
impl JavaRegexInput for LiveReader<'_> {
    type Error=ReaderFailure;
    fn len(&self) -> usize {self.region_end}
    fn source_len(&self) -> Result<usize, Self::Error> {Ok(self.source.units.borrow().len())}
    fn unit_at(&self, index: usize) -> Result<u16, Self::Error> {
        if index>=self.source.fail_at {return Err(ReaderFailure(index));}
        let mut data=self.source.units.borrow_mut();
        if index==0 && self.source.change_on_read.replace(false) {data[1]=0x63;}
        Ok(data[index])
    }
}
fn reader_observe(pattern: &str, text: &str, fail_at: usize) {
    let source=ReaderSequence::new(text,fail_at);
    let reader=LiveReader{source:&source,region_end:source.units.borrow().len()};
    match java_regex_first_match_reader(&pattern.encode_utf16().collect::<Vec<_>>(),&reader,false,0) {
        Ok(Some((matched,_)))=>println!("{pattern}={},{},{}",matched.start,matched.end,String::from_utf16(&source.units.borrow()[matched.start..matched.end]).unwrap()),
        Ok(None)=>println!("{pattern}=none"),
        Err(ReaderFailure(index))=>println!("{pattern}=IllegalStateException:unit{index}"),
    }
}
fn reader_observations() {
    reader_observe("(a|..)","ab",1);
    reader_observe("(a|..)$","ab",1);
    reader_observe("(z|..)","ab",1);
    reader_observe("a+","aaaa",3);
    reader_observe("a?","ab",1);
    reader_observe("z","ab",1);
    let changing=ReaderSequence::new("ab",3);changing.change_on_read.set(true);
    let reader=LiveReader{source:&changing,region_end:2};
    println!("live-mutation={}",java_regex_first_match_reader(&"ab".encode_utf16().collect::<Vec<_>>(),&reader,true,0).unwrap().is_some());
    let growing=ReaderSequence::new("a",3);
    let before=LiveReader{source:&growing,region_end:1};
    growing.units.borrow_mut().push(0x62);
    let pattern="b".encode_utf16().collect::<Vec<_>>();
    println!("before-reset={}",java_regex_first_match_reader(&pattern,&before,false,0).unwrap().is_some());
    let after=LiveReader{source:&growing,region_end:growing.units.borrow().len()};
    let matched=java_regex_first_match_reader(&pattern,&after,false,0).unwrap().unwrap().0;
    println!("after-reset=true,{},{}",matched.start,matched.end);
    backtracking_observations();
}

fn backtracking_observations() {
    let cases=[("(a|ab)b","abb"),("(a|aa)*","aaaa"),("(a(b)?)+","aba"),(".{0,2}","a😀b"),
        ("(a?){2}","a"),("(a?){0,3}","a"),("((a)?)*","a"),("(())+",""),("((a|b)*)b","abab"),("(^)*a","a"),("((?:)*)*",""),
        ("(^)+a","a"),("(^){0,3}a","a"),("(^){2}a","a"),("()*a","a"),("()+a","a"),
        ("(())*a","a"),("(?:(^))*a","a"),("((^))*a","a"),("(a{0})*a","a"),("(a?)*a","a"),
        ("((?:)*)*a","a"),("(?:(^)|a)*a","a"),("(a|)*a","a"),("(a*)*a","a")];
    for (i,(pattern,text)) in cases.iter().enumerate() {for (mode,full) in [("find",false),("matches",true)] {
        let pattern=pattern.encode_utf16().collect::<Vec<_>>();let input=text.encode_utf16().collect::<Vec<_>>();
        let prefix=format!("backtrack:{i}:{mode}");
        if let Some((matched,_))=java_regex_first_match_units(&pattern,&input,full,0) {
            println!("{prefix}={},{}",matched.start,matched.end);
            println!("{prefix}:group0={}",units(&input[matched.start..matched.end]));
            for (g,group) in matched.groups.iter().enumerate() {
                match group {Some((start,end))=>println!("{prefix}:group{}={}",g+1,units(&input[*start..*end])),None=>println!("{prefix}:group{}=null",g+1)}
            }
        } else {println!("{prefix}=none");}
    }}
    let input=vec![0x61;131072];let pattern="(.*)".encode_utf16().collect::<Vec<_>>();
    let matched=java_regex_first_match_units(&pattern,&input,true,0).unwrap().0;
    let (start,end)=matched.groups[0].unwrap();
    println!("long-line=true,{},{},{}",matched.start,matched.end,end-start);
}
