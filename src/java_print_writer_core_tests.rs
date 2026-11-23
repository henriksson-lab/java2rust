//! Observable PrintWriter contracts from the independent JDK19 entry oracle.
//! The local delegate intentionally contains Rc and supplies only a reentrant
//! depth witness; production monitor/Writer admission is a separate contract.
use crate::java_print_writer_core::{JavaPrintWriterCore,JavaPrintWriterDelegate,JavaPrintWriterFailureKind};
use std::{cell::{Cell,RefCell},rc::Rc};

type Text=Rc<Vec<u16>>;
type Core=JavaPrintWriterCore<Delegate>;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum ProbeError {Io,Interrupted,Unchecked}
#[derive(Clone,Debug,PartialEq,Eq)]
enum Event {Range(usize,i32,i32),Whole(usize),Flush,Close,NestedError,StreamError}
#[derive(Default)]
struct Data {
    events:Vec<Event>,units:Vec<u16>,closed:bool,allow_write_after_hook_close:bool,
    write_error:Option<ProbeError>,flush_error:Option<ProbeError>,close_error:Option<ProbeError>,
}
#[derive(Default)]
struct State {
    data:RefCell<Data>,depth:Cell<usize>,max_depth:Cell<usize>,interrupts:Cell<usize>,
    nested:RefCell<Option<Core>>,stream_error:RefCell<Option<Result<bool,ProbeError>>>,
    on_write:RefCell<Option<Rc<dyn Fn()>>>,
}
#[derive(Clone,Default)]
struct Delegate(Rc<State>);
fn text(value:&str)->Text {Rc::new(value.encode_utf16().collect())}
fn address(value:&Text)->usize {Rc::as_ptr(value) as usize}
impl Delegate {
    fn core(&self,auto:bool)->Core {Core::new(self.clone(),auto,text("\n"))}
    fn count(&self,event:Event)->usize {self.0.data.borrow().events.iter().filter(|actual|**actual==event).count()}
    fn write(&self,value:&Text,offset:i32,length:i32,whole:bool)->Result<(),ProbeError>{
        self.0.data.borrow_mut().events.push(if whole {Event::Whole(address(value))}
            else {Event::Range(address(value),offset,length)});
        let hook=self.0.on_write.borrow().clone();
        if let Some(hook)=hook {hook();}
        let nested=self.0.nested.borrow().clone();
        if let Some(nested)=nested {
            return if whole {nested.print_string(Some(value))}
                else {nested.write_string_range(value,offset,length)};
        }
        let mut data=self.0.data.borrow_mut();
        if let Some(error)=data.write_error {return Err(error);}
        if data.closed && !data.allow_write_after_hook_close {return Err(ProbeError::Io);}
        if offset<0 || length<0 || (offset as usize)>value.len()
            || (length as usize)>value.len()-(offset as usize) {return Err(ProbeError::Unchecked);}
        data.units.extend_from_slice(&value[offset as usize..(offset+length)as usize]);Ok(())
    }
}
impl JavaPrintWriterDelegate for Delegate {
    type Text=Text;type Error=ProbeError;
    fn with_lock<R>(&self,action:impl FnOnce()->R)->R {
        struct Depth<'a>(&'a Cell<usize>);
        impl Drop for Depth<'_>{fn drop(&mut self){self.0.set(self.0.get()-1);}}
        let depth=self.0.depth.get()+1;self.0.depth.set(depth);
        self.0.max_depth.set(self.0.max_depth.get().max(depth));
        let _depth=Depth(&self.0.depth);action()
    }
    fn literal_text(&self,value:&'static str)->Text {text(value)}
    fn text_len(&self,value:&Text)->i32 {value.len()as i32}
    fn write_string_range(&self,value:&Text,offset:i32,length:i32)->Result<(),ProbeError>{self.write(value,offset,length,false)}
    fn write_string_whole(&self,value:&Text)->Result<(),ProbeError>{self.write(value,0,value.len()as i32,true)}
    fn flush(&self)->Result<(),ProbeError>{
        {let mut data=self.0.data.borrow_mut();data.events.push(Event::Flush);
            if let Some(error)=data.flush_error {return Err(error);}}
        if let Some(nested)=self.0.nested.borrow().clone(){return nested.flush();}Ok(())
    }
    fn close(&self)->Result<(),ProbeError>{
        {let mut data=self.0.data.borrow_mut();data.events.push(Event::Close);
            if let Some(error)=data.close_error {return Err(error);}data.closed=true;}
        if let Some(nested)=self.0.nested.borrow().clone(){return nested.close();}Ok(())
    }
    fn nested_print_writer_error(&self)->Option<Result<bool,ProbeError>>{
        self.0.data.borrow_mut().events.push(Event::NestedError);
        self.0.nested.borrow().clone().map(|nested|nested.check_error())
    }
    fn print_stream_error(&self)->Option<Result<bool,ProbeError>>{
        self.0.data.borrow_mut().events.push(Event::StreamError);*self.0.stream_error.borrow()
    }
    fn classify(&self,error:&ProbeError)->JavaPrintWriterFailureKind {match error {
        ProbeError::Io=>JavaPrintWriterFailureKind::Io,
        ProbeError::Interrupted=>JavaPrintWriterFailureKind::Interrupted,
        ProbeError::Unchecked=>JavaPrintWriterFailureKind::Propagate,
    }}
    fn interrupt_current_thread(&self){self.0.interrupts.set(self.0.interrupts.get()+1);}
    fn null_out_error(&self)->ProbeError {ProbeError::Unchecked}
    fn closed_error(&self)->ProbeError {ProbeError::Io}
}

#[test]
fn closed_write_skips_overload_validation_but_open_unchecked_failures_propagate(){
    let sink=Delegate::default();let writer=sink.core(false);let calls=Cell::new(0);
    assert_eq!(writer.write_delegate(|_|{calls.set(calls.get()+1);Err(ProbeError::Unchecked)}),Err(ProbeError::Unchecked));
    assert_eq!(calls.get(),1);assert!(!writer.check_error().unwrap());
    writer.close().unwrap();
    writer.write_delegate(|_|{calls.set(calls.get()+1);Err(ProbeError::Unchecked)}).unwrap();
    assert_eq!(calls.get(),1,"closed ensureOpen must precede null/range delegate validation");
    assert!(writer.check_error().unwrap());
}

#[test]
fn cloned_owner_and_fresh_wrappers_share_destination_but_not_writer_identity(){
    let sink=Delegate::default();let owner=sink.core(false);let alias=owner.clone();let other=sink.core(false);
    assert!(owner.same_reference(&alias));assert_eq!(owner.java_reference_identity(),alias.java_reference_identity());
    assert!(!owner.same_reference(&other));
    let first=text("first");let second=text("second");
    owner.print_string(Some(&first)).unwrap();alias.println_string(Some(&second)).unwrap();
    let data=sink.0.data.borrow();assert_eq!(data.units,*text("firstsecond\n"));
    assert!(matches!(data.events.as_slice(),[Event::Range(a,0,5),Event::Range(b,0,6),Event::Whole(_)]
        if *a==address(&first)&&*b==address(&second)),"original String headers and JDK19 print/println split: {:?}",data.events);
    drop(data);assert_eq!(sink.count(Event::Flush),0);
    alias.flush().unwrap();assert_eq!(sink.count(Event::Flush),1);
    owner.close().unwrap();assert!(!alias.is_open());assert!(other.is_open());
    other.print_string(Some(&first)).unwrap();assert!(other.check_error().unwrap());
}

#[test]
fn println_preserves_utf16_and_autoflush_is_not_newline_character_detection(){
    for auto in [false,true] {
        let sink=Delegate::default();let writer=sink.core(auto);
        let pair=Rc::new(vec![0xd83d,0xde00]);
        writer.write_string_range(&pair,0,1).unwrap();writer.flush().unwrap();
        writer.write_string_range(&pair,1,1).unwrap();writer.print_string(Some(&text("a\n"))).unwrap();
        assert_eq!(sink.count(Event::Flush),1,"print containing LF does not auto-flush");
        writer.println_string(None).unwrap();
        assert_eq!(sink.count(Event::Flush),1+usize::from(auto));
        assert!(!writer.check_error().unwrap());
        assert_eq!(sink.count(Event::Flush),2+usize::from(auto),"checkError flushes open delegate");
        let mut expected=vec![0xd83d,0xde00];expected.extend("a\nnull\n".encode_utf16());
        assert_eq!(sink.0.data.borrow().units,expected);
    }
}

#[test]
fn nested_owner_keeps_own_autoflush_and_delegates_error_only_while_open(){
    let sink=Delegate::default();let inner=sink.core(true);
    let forwarding=Delegate::default();*forwarding.0.nested.borrow_mut()=Some(inner.clone());
    let outer=forwarding.core(false);
    outer.println_string(Some(&text("nested"))).unwrap();
    assert_eq!(sink.count(Event::Flush),0,"outer writes through Writer.write, not inner.println");
    outer.flush().unwrap();assert_eq!(sink.count(Event::Flush),1);
    sink.0.data.borrow_mut().write_error=Some(ProbeError::Io);
    outer.print_string(Some(&text("lost"))).unwrap();assert!(outer.check_error().unwrap());
    assert_eq!(sink.count(Event::Flush),3,"outer checkError flushes outer then delegates inner checkError");
    outer.close().unwrap();assert_eq!(sink.count(Event::Close),1);assert!(!inner.is_open());
    assert!(!outer.check_error().unwrap(),"closed outer no longer delegates sticky inner error");
    assert!(inner.check_error().unwrap());
}

#[test]
fn io_failures_are_sticky_and_close_retries_only_after_failed_close(){
    let sink=Delegate::default();let writer=sink.core(false);
    sink.0.data.borrow_mut().write_error=Some(ProbeError::Io);
    writer.println_string(Some(&text("lost"))).unwrap();assert!(writer.check_error().unwrap());
    sink.0.data.borrow_mut().write_error=None;writer.print_string(Some(&text("ok"))).unwrap();
    assert!(writer.check_error().unwrap());assert_eq!(sink.0.data.borrow().units,*text("ok"));
    sink.0.data.borrow_mut().flush_error=Some(ProbeError::Io);writer.flush().unwrap();
    sink.0.data.borrow_mut().close_error=Some(ProbeError::Io);
    writer.close().unwrap();writer.close().unwrap();assert_eq!(sink.count(Event::Close),2);assert!(writer.is_open());
    sink.0.data.borrow_mut().close_error=None;writer.close().unwrap();writer.close().unwrap();
    assert_eq!(sink.count(Event::Close),3);assert!(!writer.is_open());assert!(writer.check_error().unwrap());
    let clean=Delegate::default();let clean_writer=clean.core(false);
    clean_writer.close().unwrap();clean_writer.close().unwrap();assert_eq!(clean.count(Event::Close),1);
}

#[test]
fn interruption_is_write_specific_and_unchecked_delegate_failures_propagate(){
    let sink=Delegate::default();let writer=sink.core(false);
    sink.0.data.borrow_mut().write_error=Some(ProbeError::Interrupted);
    writer.print_string(Some(&text("a"))).unwrap();writer.new_line().unwrap();
    assert_eq!(sink.0.interrupts.get(),2);assert!(!writer.check_error().unwrap());
    sink.0.data.borrow_mut().flush_error=Some(ProbeError::Interrupted);writer.flush().unwrap();
    sink.0.data.borrow_mut().flush_error=None;assert!(writer.check_error().unwrap());
    sink.0.data.borrow_mut().close_error=Some(ProbeError::Interrupted);writer.close().unwrap();
    assert!(writer.is_open());assert_eq!(sink.0.interrupts.get(),2,"flush/close InterruptedIOException set trouble, not interrupt flag");
    let unchecked=Delegate::default();let target=unchecked.core(false);
    unchecked.0.data.borrow_mut().write_error=Some(ProbeError::Unchecked);
    assert_eq!(target.print_string(Some(&text("x"))),Err(ProbeError::Unchecked));
    unchecked.0.data.borrow_mut().flush_error=Some(ProbeError::Unchecked);
    assert_eq!(target.flush(),Err(ProbeError::Unchecked));
    unchecked.0.data.borrow_mut().close_error=Some(ProbeError::Unchecked);
    assert_eq!(target.close(),Err(ProbeError::Unchecked));assert!(target.is_open());
}

#[test]
fn object_conversion_occurs_once_before_closed_output_validation(){
    let sink=Delegate::default();let writer=sink.core(false);let conversions=Cell::new(0);
    let value=text("object");writer.println_object(||{assert_eq!(sink.0.depth.get(),0);conversions.set(conversions.get()+1);Ok(Some(value.clone()))}).unwrap();
    writer.close().unwrap();
    writer.println_object(||{conversions.set(conversions.get()+1);Ok(Some(value.clone()))}).unwrap();
    assert_eq!(conversions.get(),2);assert_eq!(sink.0.data.borrow().units,*text("object\n"));
    assert!(writer.check_error().unwrap());
    assert_eq!(writer.println_object(||{conversions.set(conversions.get()+1);Err(ProbeError::Unchecked)}),Err(ProbeError::Unchecked));
    assert_eq!(conversions.get(),3);
}

#[test]
fn error_query_delegation_does_not_swallow_unchecked_or_io_query_failures(){
    let sink=Delegate::default();let writer=sink.core(false);
    *sink.0.stream_error.borrow_mut()=Some(Ok(true));assert!(writer.check_error().unwrap());
    *sink.0.stream_error.borrow_mut()=Some(Err(ProbeError::Io));assert_eq!(writer.check_error(),Err(ProbeError::Io));
    *sink.0.stream_error.borrow_mut()=Some(Err(ProbeError::Unchecked));assert_eq!(writer.check_error(),Err(ProbeError::Unchecked));
    writer.close().unwrap();assert_eq!(writer.check_error(),Err(ProbeError::Unchecked),
        "captured PrintStream query survives close, unlike a nested Writer query");
}

#[test]
fn delegate_callback_can_reenter_close_without_borrowing_core_state_guard(){
    let sink=Delegate::default();let writer=sink.core(false);let alias=writer.clone();
    *sink.0.on_write.borrow_mut()=Some(Rc::new(move||{alias.close().unwrap();}));
    writer.print_string(Some(&text("reenter"))).unwrap();
    *sink.0.on_write.borrow_mut()=None;
    assert!(!writer.is_open());assert_eq!(sink.count(Event::Close),1);
    assert!(writer.check_error().unwrap());assert_eq!(sink.0.depth.get(),0);
    assert!(sink.0.max_depth.get()>=2,"same-thread monitor witness admitted nested close");
}

#[test]
fn newline_autoflush_rereads_out_after_reentrant_close_instead_of_flushing_stale_delegate(){
    let sink=Delegate::default();sink.0.data.borrow_mut().allow_write_after_hook_close=true;
    let writer=sink.core(true);let alias=writer.clone();
    *sink.0.on_write.borrow_mut()=Some(Rc::new(move||{alias.close().unwrap();}));
    assert_eq!(writer.new_line(),Err(ProbeError::Unchecked),"out became null before autoFlush access");
    *sink.0.on_write.borrow_mut()=None;
    assert!(!writer.is_open());assert_eq!(sink.count(Event::Flush),0);
    assert_eq!(sink.count(Event::Close),1);assert_eq!(sink.0.depth.get(),0);
}
