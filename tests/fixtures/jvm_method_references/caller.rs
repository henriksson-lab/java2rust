include!("component.rs");
mod probe_local {
 use super::{JvmContext,with_selected_jvm_callbacks};
 use java2rust_jvm::{Jvm,JavaRef,JavaValue,JavaArgument as A,Error};
 fn u(s:&str)->Vec<u16>{s.encode_utf16().collect()}
 fn source<'a,'v>(ctx:&'a JvmContext<'v>)->&'a java2rust_jvm::JavaClass<'v>{ctx._definitions.classes.get("refprobe.RefProbe").unwrap().class()}
 fn call<'v>(ctx:&JvmContext<'v>,name:&str,descriptor:&str,args:&[A<'_>])->java2rust_jvm::Result<'v,JavaValue<'v>>{
  ctx.vm.declared_method(source(ctx),&u(name),&u(descriptor))?.invoke_static(args)
 }
 fn sam<'v>(ctx:&JvmContext<'v>,object:&JavaRef<'v>,owner:&str,name:&str,descriptor:&str,args:&[A<'_>])->java2rust_jvm::Result<'v,JavaValue<'v>>{
  let class=if owner=="refprobe.Loader"{ctx._definitions.classes.get(owner).unwrap().class().clone()}else{ctx.vm.load_class(&u(owner),false)?};
  ctx.vm.declared_method(&class,&u(name),&u(descriptor))?.prepare_public_interface()?.invoke_interface(Some(object),args)
 }
 fn text<'v>(ctx:&JvmContext<'v>,object:&JavaRef<'v>)->java2rust_jvm::Result<'v,String>{Ok(String::from_utf16(&ctx.vm.string_units(object)?).unwrap())}
 pub fn run(){
  let mut vm=Jvm::start("",true).unwrap();
  assert!(matches!(vm.load_class(&u("refprobe.RefProbe"),false),Err(Error::Java(_))));
  with_selected_jvm_callbacks(&vm,|ctx|{
   let f=call(ctx,"parser","()Ljava/util/function/Function;",&[])?.into_reference()?.unwrap();let input=vm.new_string(&u("17"))?;
   let number=sam(ctx,&f,"java.util.function.Function","apply","(Ljava/lang/Object;)Ljava/lang/Object;",&[A::Reference(Some(&input))])?.into_reference()?.unwrap();
   let integer=vm.load_class(&u("java.lang.Integer"),false)?;println!("parse={}",vm.declared_method(&integer,&u("intValue"),&u("()I"))?.invoke_virtual(Some(&number),&[])?.into_int()?);
   let empty=call(ctx,"empty","()Ljava/util/function/Supplier;",&[])?.into_reference()?.unwrap();
   let value=sam(ctx,&empty,"java.util.function.Supplier","get","()Ljava/lang/Object;",&[])?.into_reference()?.unwrap();println!("empty={}",vm.string_units(&value)?.len());
   let x=vm.new_string(&u("x"))?;let y=vm.new_string(&u("y"))?;
   let join=call(ctx,"concat","(Ljava/lang/String;)Ljava/util/function/Function;",&[A::Reference(Some(&x))])?.into_reference()?.unwrap();
   let value=sam(ctx,&join,"java.util.function.Function","apply","(Ljava/lang/Object;)Ljava/lang/Object;",&[A::Reference(Some(&y))])?.into_reference()?.unwrap();println!("concat={}",text(ctx,&value)?);
   match call(ctx,"concat","(Ljava/lang/String;)Ljava/util/function/Function;",&[A::Reference(None)]){Err(Error::Java(e))=>println!("null={}",String::from_utf16(&vm.class_name(&vm.class_of(&e)?)?).unwrap()),Err(e)=>return Err(e),Ok(_)=>panic!("null capture accepted")}
   let comparator=call(ctx,"compare","()Ljava/util/Comparator;",&[])?.into_reference()?.unwrap();let box_int=vm.declared_method(&integer,&u("valueOf"),&u("(I)Ljava/lang/Integer;"))?;
   let a=box_int.invoke_static(&[A::Int(3)])?.into_reference()?.unwrap();let b=box_int.invoke_static(&[A::Int(9)])?.into_reference()?.unwrap();
   println!("compare={}",sam(ctx,&comparator,"java.util.Comparator","compare","(Ljava/lang/Object;Ljava/lang/Object;)I",&[A::Reference(Some(&a)),A::Reference(Some(&b))])?.into_int()?);
   let path=call(ctx,"path","()Ljava/util/function/Function;",&[])?.into_reference()?.unwrap();let name=vm.new_string(&u("a/b"))?;
   let value=sam(ctx,&path,"java.util.function.Function","apply","(Ljava/lang/Object;)Ljava/lang/Object;",&[A::Reference(Some(&name))])?.into_reference()?.unwrap();
   let object=vm.load_class(&u("java.lang.Object"),false)?;let to_string=vm.declared_method(&object,&u("toString"),&u("()Ljava/lang/String;"))?;
   let display=to_string.invoke_virtual(Some(&value),&[])?.into_reference()?.unwrap();println!("path={}",text(ctx,&display)?);
   let loader=call(ctx,"loader","()Lrefprobe/Loader;",&[])?.into_reference()?.unwrap();let name=vm.new_string(&u("refprobe.RefProbe"))?;
   let class_object=sam(ctx,&loader,"refprobe.Loader","apply","(Ljava/lang/String;)Ljava/lang/Class;",&[A::Reference(Some(&name))])?.into_reference()?.unwrap();
   let class_type=vm.load_class(&u("java.lang.Class"),false)?;let name=vm.declared_method(&class_type,&u("getName"),&u("()Ljava/lang/String;"))?.invoke_virtual(Some(&class_object),&[])?.into_reference()?.unwrap();println!("class={}",text(ctx,&name)?);
   let name=vm.new_string(&u("refprobe.Missing"))?;
   match sam(ctx,&loader,"refprobe.Loader","apply","(Ljava/lang/String;)Ljava/lang/Class;",&[A::Reference(Some(&name))]){Err(Error::Java(e))=>{
    assert_eq!(vm.class_name(&vm.class_of(&e)?)?,u("java.lang.ClassNotFoundException"));let throwable=vm.load_class(&u("java.lang.Throwable"),false)?;
    let message=vm.declared_method(&throwable,&u("getMessage"),&u("()Ljava/lang/String;"))?.invoke_virtual(Some(&e),&[])?.into_reference()?.unwrap();println!("missing={}",text(ctx,&message)?);
   },Err(e)=>return Err(e),Ok(_)=>panic!("missing class accepted")}
   let probe=vm.declared_constructor(source(ctx),&u("(I)V"))?.begin_birth()?.finish(&[A::Int(2)])?;
   let bound=vm.declared_method(source(ctx),&u("bound"),&u("()Ljava/util/function/Consumer;"))?.invoke_virtual(Some(&probe),&[])?.into_reference()?.unwrap();let input=vm.new_string(&u("5"))?;
   for _ in 0..2 {sam(ctx,&bound,"java.util.function.Consumer","accept","(Ljava/lang/Object;)V",&[A::Reference(Some(&input))])?.into_void()?;}
   println!("bound={}",vm.declared_method(source(ctx),&u("get"),&u("()I"))?.invoke_virtual(Some(&probe),&[])?.into_int()?);
   Ok(())
  }).unwrap();vm.close().unwrap();
 }
}
fn main(){probe_local::run()}
