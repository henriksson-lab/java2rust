include!("component.rs");
mod probe_local {
    use super::{JvmContext,with_selected_jvm_callbacks};
    use java2rust_jvm::{Jvm,JavaValue,JavaArgument as A};
    fn units(value:&str)->Vec<u16>{value.encode_utf16().collect()}
    fn call<'v>(ctx:&JvmContext<'v>,name:&str,descriptor:&str,args:&[A<'_>])->java2rust_jvm::Result<'v,JavaValue<'v>>{
        let source=ctx._definitions.classes.get("concatprobe.ConcatProbe").unwrap().class();
        ctx.vm.declared_method(source,&units(name),&units(descriptor))?.invoke_static(args)
    }
    fn text<'v>(ctx:&JvmContext<'v>,name:&str,descriptor:&str,args:&[A<'_>])->java2rust_jvm::Result<'v,String>{
        let value=call(ctx,name,descriptor,args)?.into_reference()?.unwrap();
        Ok(String::from_utf16(&ctx.vm.string_units(&value)?).unwrap())
    }
    pub fn run(){
        let mut vm=Jvm::start("",true).unwrap();
        with_selected_jvm_callbacks(&vm,|ctx|{
            println!("message={}",text(ctx,"message","()Ljava/lang/String;",&[])?);
            let input=vm.new_string(&units(" a "))?;
            println!("local={}",text(ctx,"local","(Ljava/lang/String;)Ljava/lang/String;",&[A::Reference(Some(&input))])?);
            println!("null={}",text(ctx,"nullable","()Ljava/lang/String;",&[])?);
            let input=vm.new_string(&[0xd800,0,0xdfff])?;
            let value=call(ctx,"utf16","(Ljava/lang/String;)Ljava/lang/String;",&[A::Reference(Some(&input))])?.into_reference()?.unwrap();
            let encoded=vm.string_units(&value)?.iter().map(|unit|unit.to_string()).collect::<Vec<_>>().join(",");
            println!("utf16={encoded}");
            for(label,input)in [("fresh","value"),("empty","")]{
                let input=vm.new_string(&units(input))?;
                println!("{label}={}",call(ctx,"fresh","(Ljava/lang/String;)Z",&[A::Reference(Some(&input))])?.into_boolean()?);
            }
            println!("constant={}",call(ctx,"constant","()Z",&[])?.into_boolean()?);
            println!("order={}",text(ctx,"sequence","()Ljava/lang/String;",&[])?);
            println!("exception={}",text(ctx,"exceptionOrder","()Ljava/lang/String;",&[])?);
            Ok(())
        }).unwrap();
        vm.close().unwrap();
    }
}
fn main(){probe_local::run();}
