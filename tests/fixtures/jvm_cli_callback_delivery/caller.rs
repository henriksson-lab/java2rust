
include!("component.rs");
mod probe_local {
use super::with_selected_jvm_callbacks;
use java2rust_jvm::{JavaArgument as A,JavaRef,JavaClass,Method,Constructor,Jvm,Error};
fn u(s:&str)->Vec<u16>{s.encode_utf16().collect()}
fn hex(units:&[u16])->String{use std::fmt::Write;let mut out=String::new();for unit in units{write!(out,"{unit:04x}").unwrap();}out}
fn encoded<'a>(vm:&'a Jvm,value:Option<&JavaRef<'a>>)->java2rust_jvm::Result<'a,String>{match value{Some(value)=>Ok(hex(&vm.string_units(value)?)),None=>Ok("-".into())}}
struct Methods<'a>{strings:Vec<Method<'a>>,args:Method<'a>,sep:Method<'a>,bools:Vec<Method<'a>>,type_:Method<'a>,class_name:Method<'a>,string_class:JavaClass<'a>}
fn method<'a>(vm:&'a Jvm,class:&JavaClass<'a>,name:&str,desc:&str)->java2rust_jvm::Result<'a,Method<'a>>{vm.declared_method(class,&u(name),&u(desc))}
fn emit<'a>(vm:&'a Jvm,ctors:&[Constructor<'a>],m:&Methods<'a>,desc:&JavaRef<'a>,long:&JavaRef<'a>,tag:&str,mode:usize,input:Option<Vec<u16>>,arg:bool)->java2rust_jvm::Result<'a,()>{
 let prefix=format!("case|{tag}|{mode}|{}|",input.as_ref().map_or_else(||"-".into(),|v|hex(v)));
 let input=input.as_ref().map(|units|vm.new_string(units)).transpose()?;
 let arguments=match mode{0=>vec![A::Reference(input.as_ref()),A::Boolean(arg),A::Reference(Some(desc))],1=>vec![A::Reference(input.as_ref()),A::Reference(Some(desc))],2=>vec![A::Reference(input.as_ref()),A::Reference(Some(long)),A::Boolean(arg),A::Reference(Some(desc))],_=>panic!("mode")};
 let result=ctors[mode].begin_birth().and_then(|birth|birth.finish(&arguments));
 match result{
  Ok(object)=>{
   let mut refs=Vec::new();for getter in &m.strings{refs.push(getter.invoke_virtual(Some(&object),&[])?.into_reference()?);}
   let type_=m.type_.invoke_virtual(Some(&object),&[])?.into_reference()?.expect("actual Class field");
   let type_name=m.class_name.invoke_virtual(Some(&type_),&[])?.into_reference()?.expect("Class name");
   let count=m.args.invoke_virtual(Some(&object),&[])?.into_int()?;let separator=m.sep.invoke_virtual(Some(&object),&[])?.into_char()?;
   let mut bools=Vec::new();for getter in &m.bools{bools.push(getter.invoke_virtual(Some(&object),&[])?.into_boolean()?);}
   println!("{}ok|{}|{}|{}|{}|{}|{}|{:04x}|{}:{}:{}:{}:{}|{}:{}:{}:{}",prefix,encoded(vm,refs[0].as_ref())?,encoded(vm,refs[1].as_ref())?,encoded(vm,refs[2].as_ref())?,count,encoded(vm,refs[3].as_ref())?,encoded(vm,Some(&type_name))?,separator,bools[0],bools[1],bools[2],bools[3],bools[4],vm.same(refs[0].as_ref(),input.as_ref())?,vm.same(refs[1].as_ref(),if mode==2{Some(long)}else{None})?,vm.same(refs[2].as_ref(),Some(desc))?,vm.same(Some(&type_),Some(m.string_class.as_reference()))?);
  },
  Err(Error::Java(error))=>{let class=vm.class_name(&vm.class_of(&error)?)?;let message=vm.throwable_message(&error)?;println!("{}err|{}|{}",prefix,hex(&class),encoded(vm,message.as_ref())?);},
  Err(host)=>return Err(host),
 }Ok(())
}
fn getter_ref<'a>(vm:&'a Jvm,class:&JavaClass<'a>,object:&JavaRef<'a>,name:&str,desc:&str)->java2rust_jvm::Result<'a,Option<JavaRef<'a>>>{method(vm,class,name,desc)?.invoke_virtual(Some(object),&[])?.into_reference()}
fn built<'a>(vm:&'a Jvm,class:&JavaClass<'a>,m:&Methods<'a>,tag:&str,object:&JavaRef<'a>)->java2rust_jvm::Result<'a,()>{
 let mut refs=Vec::new();for name in ["getOpt","getLongOpt","getDescription","getArgName","getSince"]{refs.push(getter_ref(vm,class,object,name,"()Ljava/lang/String;")?);}
 let type_=m.type_.invoke_virtual(Some(object),&[])?.into_reference()?.expect("actual Class");
 let type_name=m.class_name.invoke_virtual(Some(&type_),&[])?.into_reference()?.expect("Class name");
 let args=m.args.invoke_virtual(Some(object),&[])?.into_int()?;let separator=m.sep.invoke_virtual(Some(object),&[])?.into_char()?;
 let optional=m.bools[3].invoke_virtual(Some(object),&[])?.into_boolean()?;let required=m.bools[4].invoke_virtual(Some(object),&[])?.into_boolean()?;
 let deprecated=getter_ref(vm,class,object,"getDeprecated","()Lorg/apache/commons/cli/DeprecatedAttributes;")?;
 let values=getter_ref(vm,class,object,"getValuesList","()Ljava/util/List;")?.expect("real values list");
 let array_list=vm.load_class(&u("java.util.ArrayList"),false)?;
 let size=method(vm,&array_list,"size","()I")?.invoke_virtual(Some(&values),&[])?.into_int()?;
 println!("builder-{tag}|{}|{}|{}|{}|{}|{}|{}|{:04x}|{}:{}|{}|{}",encoded(vm,refs[0].as_ref())?,encoded(vm,refs[1].as_ref())?,encoded(vm,refs[2].as_ref())?,args,encoded(vm,refs[3].as_ref())?,encoded(vm,refs[4].as_ref())?,encoded(vm,Some(&type_name))?,separator,optional,required,deprecated.is_none(),size);Ok(())
}
fn builders<'a>(vm:&'a Jvm,class:&JavaClass<'a>,m:&Methods<'a>,desc:&JavaRef<'a>,long:&JavaRef<'a>)->java2rust_jvm::Result<'a,()>{
 let factory=method(vm,class,"builder","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;")?;
 let input=vm.new_string(&u("builder"))?;let arg=vm.new_string(&[97,114,103,0xdfff])?;let since=vm.new_string(&[118,0xd800])?;
 let next_desc=vm.new_string(&[110,101,120,116,0xdfff])?;let next_long=vm.new_string(&[110,101,120,116,0xd800])?;
 let b=factory.invoke_static(&[A::Reference(Some(&input))])?.into_reference()?.expect("Builder");
 let builder_class=vm.class_of(&b)?;let build=method(vm,&builder_class,"build","()Lorg/apache/commons/cli/Option;")?;
 let initial=build.invoke_virtual(Some(&b),&[])?.into_reference()?.expect("Option");built(vm,class,m,"default",&initial)?;
 let long_builder=factory.invoke_static(&[A::Reference(None)])?.into_reference()?.expect("Builder");
 let set_long=method(vm,&builder_class,"longOpt","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;")?;
 let long_result=set_long.invoke_virtual(Some(&long_builder),&[A::Reference(Some(long))])?.into_reference()?.expect("fluent Builder");assert!(vm.same(Some(&long_result),Some(&long_builder))?);
 let long_option=build.invoke_virtual(Some(&long_builder),&[])?.into_reference()?.expect("Option");built(vm,class,m,"long",&long_option)?;
 let invalid=factory.invoke_static(&[A::Reference(None)])?.into_reference()?.expect("Builder");
 match build.invoke_virtual(Some(&invalid),&[]){Err(Error::Java(error))=>{let name=vm.class_name(&vm.class_of(&error)?)?;let message=vm.throwable_message(&error)?;println!("builder-error|{}|{}",hex(&name),encoded(vm,message.as_ref())?);},Err(host)=>return Err(host),Ok(_)=>panic!("missing builder error")}
 let mut fluent=Vec::new();
 for (name,descriptor,argument) in [
  ("argName","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",A::Reference(Some(&arg))),
  ("desc","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",A::Reference(Some(desc))),
  ("longOpt","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",A::Reference(Some(long))),
  ("numberOfArgs","(I)Lorg/apache/commons/cli/Option$Builder;",A::Int(2)),
  ("optionalArg","(Z)Lorg/apache/commons/cli/Option$Builder;",A::Boolean(true)),
  ("required","(Z)Lorg/apache/commons/cli/Option$Builder;",A::Boolean(true)),
  ("since","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",A::Reference(Some(&since))),
  ("valueSeparator","(C)Lorg/apache/commons/cli/Option$Builder;",A::Char(0xdfff)),
  ("type","(Ljava/lang/Class;)Lorg/apache/commons/cli/Option$Builder;",A::Reference(None)),
 ]{let returned=method(vm,&builder_class,name,descriptor)?.invoke_virtual(Some(&b),&[argument])?.into_reference()?.expect("fluent Builder");fluent.push(vm.same(Some(&returned),Some(&b))?);}
 println!("builder-fluent|{}",fluent.iter().map(|v|v.to_string()).collect::<Vec<_>>().join(":"));
 let configured=build.invoke_virtual(Some(&b),&[])?.into_reference()?.expect("Option");built(vm,class,m,"configured",&configured)?;
 for (name,descriptor,argument) in [
  ("desc","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",A::Reference(Some(&next_desc))),
  ("longOpt","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",A::Reference(Some(&next_long))),
  ("numberOfArgs","(I)Lorg/apache/commons/cli/Option$Builder;",A::Int(4)),
  ("required","(Z)Lorg/apache/commons/cli/Option$Builder;",A::Boolean(false)),
 ]{let returned=method(vm,&builder_class,name,descriptor)?.invoke_virtual(Some(&b),&[argument])?.into_reference()?.expect("fluent Builder");assert!(vm.same(Some(&returned),Some(&b))?);}
 let mutated=build.invoke_virtual(Some(&b),&[])?.into_reference()?.expect("Option");built(vm,class,m,"mutated",&mutated)?;built(vm,class,m,"snapshot",&configured)?;
 let get=|object:&JavaRef<'a>,name:&str|getter_ref(vm,class,object,name,"()Ljava/lang/String;");
 let initial_values=getter_ref(vm,class,&initial,"getValuesList","()Ljava/util/List;")?;let configured_values=getter_ref(vm,class,&configured,"getValuesList","()Ljava/util/List;")?;let mutated_values=getter_ref(vm,class,&mutated,"getValuesList","()Ljava/util/List;")?;
 let identities=[!vm.same(Some(&initial),Some(&configured))?,!vm.same(Some(&configured),Some(&mutated))?,vm.same(get(&configured,"getOpt")?.as_ref(),Some(&input))?,vm.same(get(&mutated,"getOpt")?.as_ref(),Some(&input))?,vm.same(get(&configured,"getDescription")?.as_ref(),Some(desc))?,vm.same(get(&mutated,"getDescription")?.as_ref(),Some(&next_desc))?,vm.same(get(&configured,"getLongOpt")?.as_ref(),Some(long))?,vm.same(get(&mutated,"getLongOpt")?.as_ref(),Some(&next_long))?,vm.same(get(&configured,"getArgName")?.as_ref(),Some(&arg))?,vm.same(get(&configured,"getSince")?.as_ref(),Some(&since))?,!vm.same(initial_values.as_ref(),configured_values.as_ref())?,!vm.same(configured_values.as_ref(),mutated_values.as_ref())?];
 println!("builder-identity|{}",identities.iter().map(|v|v.to_string()).collect::<Vec<_>>().join(":"));
 let type_setter=method(vm,&builder_class,"type","(Ljava/lang/Class;)Lorg/apache/commons/cli/Option$Builder;")?;let integer=vm.load_class(&u("java.lang.Integer"),false)?;
 type_setter.invoke_virtual(Some(&b),&[A::Reference(Some(integer.as_reference()))])?.into_reference()?;
 let typed=build.invoke_virtual(Some(&b),&[])?.into_reference()?.expect("Option");built(vm,class,m,"typed",&typed)?;
 type_setter.invoke_virtual(Some(&b),&[A::Reference(None)])?.into_reference()?;
 let reset=build.invoke_virtual(Some(&b),&[])?.into_reference()?.expect("Option");built(vm,class,m,"reset-type",&reset)?;
 let initial_type=m.type_.invoke_virtual(Some(&initial),&[])?.into_reference()?;let typed_type=m.type_.invoke_virtual(Some(&typed),&[])?.into_reference()?;let reset_type=m.type_.invoke_virtual(Some(&reset),&[])?.into_reference()?;
 println!("builder-types|{}:{}:{}",vm.same(initial_type.as_ref(),Some(m.string_class.as_reference()))?,vm.same(typed_type.as_ref(),Some(integer.as_reference()))?,vm.same(reset_type.as_ref(),Some(m.string_class.as_reference()))?);Ok(())
}
fn values<'a>(vm:&'a Jvm,class:&JavaClass<'a>,option:&JavaRef<'a>)->java2rust_jvm::Result<'a,JavaRef<'a>>{Ok(getter_ref(vm,class,option,"getValuesList","()Ljava/util/List;")?.expect("actual values list"))}
fn observed_value<'a>(vm:&'a Jvm,list:&JavaRef<'a>,index:i32)->java2rust_jvm::Result<'a,Option<JavaRef<'a>>>{let array_list=vm.load_class(&u("java.util.ArrayList"),false)?;method(vm,&array_list,"get","(I)Ljava/lang/Object;")?.invoke_virtual(Some(list),&[A::Int(index)])?.into_reference()}
fn state<'a>(vm:&'a Jvm,class:&JavaClass<'a>,tag:&str,option:&JavaRef<'a>,alias:&JavaRef<'a>)->java2rust_jvm::Result<'a,()>{
 let list=values(vm,class,option)?;let array_list=vm.load_class(&u("java.util.ArrayList"),false)?;
 let size=method(vm,&array_list,"size","()I")?.invoke_virtual(Some(&list),&[])?.into_int()?;let mut tokens=Vec::new();
 for index in 0..size{tokens.push(encoded(vm,observed_value(vm,&list,index)?.as_ref())?);}
 let args=method(vm,class,"getArgs","()I")?.invoke_virtual(Some(option),&[])?.into_int()?;
 let separator=method(vm,class,"hasValueSeparator","()Z")?.invoke_virtual(Some(option),&[])?.into_boolean()?;
 println!("values-{tag}|{args}|{separator}|{size}|{}|{}",tokens.join(","),vm.same(Some(&list),Some(alias))?);Ok(())
}
fn process<'a>(vm:&'a Jvm,class:&JavaClass<'a>,tag:&str,option:&JavaRef<'a>,input:Option<&JavaRef<'a>>)->java2rust_jvm::Result<'a,()>{
 match method(vm,class,"processValue","(Ljava/lang/String;)V")?.invoke_virtual(Some(option),&[A::Reference(input)]){
  Ok(value)=>{value.into_void()?;println!("process-{tag}|ok");},
  Err(Error::Java(error))=>{let name=vm.class_name(&vm.class_of(&error)?)?;let message=if name==u("java.lang.IllegalArgumentException"){encoded(vm,vm.throwable_message(&error)?.as_ref())?}else{"-".into()};println!("process-{tag}|err|{}|{message}",hex(&name));},
  Err(host)=>return Err(host),
 }Ok(())
}
fn state_option<'a>(vm:&'a Jvm,class:&JavaClass<'a>,name:&str,count:i32,separator:u16)->java2rust_jvm::Result<'a,JavaRef<'a>>{
 let name=vm.new_string(&u(name))?;let b=method(vm,class,"builder","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;")?.invoke_static(&[A::Reference(Some(&name))])?.into_reference()?.expect("Builder");let builder_class=vm.class_of(&b)?;
 method(vm,&builder_class,"numberOfArgs","(I)Lorg/apache/commons/cli/Option$Builder;")?.invoke_virtual(Some(&b),&[A::Int(count)])?.into_reference()?;
 method(vm,&builder_class,"valueSeparator","(C)Lorg/apache/commons/cli/Option$Builder;")?.invoke_virtual(Some(&b),&[A::Char(separator)])?.into_reference()?;
 Ok(method(vm,&builder_class,"build","()Lorg/apache/commons/cli/Option;")?.invoke_virtual(Some(&b),&[])?.into_reference()?.expect("Option"))
}
fn clear<'a>(vm:&'a Jvm,class:&JavaClass<'a>,option:&JavaRef<'a>)->java2rust_jvm::Result<'a,()>{method(vm,class,"clearValues","()V")?.invoke_virtual(Some(option),&[])?.into_void()}
fn stateful<'a>(vm:&'a Jvm,class:&JavaClass<'a>)->java2rust_jvm::Result<'a,()>{
 let finite=state_option(vm,class,"finite",2,61)?;let finite_list=values(vm,class,&finite)?;
 process(vm,class,"finite",&finite,Some(&vm.new_string(&u("a=b=c"))?))?;state(vm,class,"finite",&finite,&finite_list)?;
 process(vm,class,"full",&finite,Some(&vm.new_string(&u("extra"))?))?;state(vm,class,"full-unchanged",&finite,&finite_list)?;
 clear(vm,class,&finite)?;state(vm,class,"finite-cleared",&finite,&finite_list)?;
 let whole=vm.new_string(&[119,104,111,108,101,0xd800])?;process(vm,class,"finite-refill",&finite,Some(&whole))?;state(vm,class,"finite-refill",&finite,&finite_list)?;
 println!("value-identity|finite|{}",vm.same(observed_value(vm,&finite_list,0)?.as_ref(),Some(&whole))?);
 let single=state_option(vm,class,"single",1,61)?;let single_list=values(vm,class,&single)?;let unsplit=vm.new_string(&u("one=two"))?;
 process(vm,class,"single",&single,Some(&unsplit))?;state(vm,class,"single",&single,&single_list)?;println!("value-identity|single|{}",vm.same(observed_value(vm,&single_list,0)?.as_ref(),Some(&unsplit))?);
 let unlimited=state_option(vm,class,"unlimited",-2,61)?;let unlimited_list=values(vm,class,&unlimited)?;
 process(vm,class,"unlimited",&unlimited,Some(&vm.new_string(&[61,97,61,61,0xd800,61])?))?;state(vm,class,"unlimited",&unlimited,&unlimited_list)?;
 clear(vm,class,&unlimited)?;state(vm,class,"unlimited-cleared",&unlimited,&unlimited_list)?;
 let tail=vm.new_string(&u("tail"))?;process(vm,class,"unlimited-refill",&unlimited,Some(&tail))?;state(vm,class,"unlimited-refill",&unlimited,&unlimited_list)?;
 println!("value-identity|unlimited|{}",vm.same(observed_value(vm,&unlimited_list,0)?.as_ref(),Some(&tail))?);
 let none=state_option(vm,class,"none",-1,0)?;let none_list=values(vm,class,&none)?;process(vm,class,"noargs",&none,Some(&vm.new_string(&u("blocked"))?))?;state(vm,class,"noargs-unchanged",&none,&none_list)?;
 let plain=state_option(vm,class,"plain",2,0)?;let plain_list=values(vm,class,&plain)?;let raw=vm.new_string(&[97,61,98,0xdfff])?;
 process(vm,class,"plain",&plain,Some(&raw))?;state(vm,class,"plain",&plain,&plain_list)?;process(vm,class,"plain-null",&plain,None)?;state(vm,class,"plain-null",&plain,&plain_list)?;
 println!("value-identity|plain|{}:{}:{}",vm.same(observed_value(vm,&plain_list,0)?.as_ref(),Some(&raw))?,observed_value(vm,&plain_list,1)?.is_none(),!vm.same(Some(&plain_list),Some(&finite_list))?);
 let null_separator=state_option(vm,class,"nullseparator",2,61)?;let null_list=values(vm,class,&null_separator)?;process(vm,class,"separator-null",&null_separator,None)?;state(vm,class,"separator-null-unchanged",&null_separator,&null_list)?;Ok(())
}
fn matching<'a>(vm:&'a Jvm,class:&JavaClass<'a>,options:&JavaRef<'a>,map:&JavaRef<'a>,list_class:&JavaClass<'a>,tag:&str,query:Option<&JavaRef<'a>>,stored:&[Option<&JavaRef<'a>>])->java2rust_jvm::Result<'a,()>{
 let invoked=method(vm,class,"getMatchingOptions","(Ljava/lang/String;)Ljava/util/List;")?.invoke_virtual(Some(options),&[A::Reference(query)]);
 let matches=match invoked{Ok(value)=>value.into_reference()?.expect("list"),Err(Error::Java(error))=>{println!("matching-{tag}|err|{}",String::from_utf16(&vm.class_name(&vm.class_of(&error)?)?).unwrap());return Ok(());},Err(error)=>return Err(error)};
 let size=method(vm,list_class,"size","()I")?.prepare_public_interface()?.invoke_interface(Some(&matches),&[])?.into_int()?;
 let get=method(vm,list_class,"get","(I)Ljava/lang/Object;")?.prepare_public_interface()?;
 let mut text=Vec::new();let mut aliases=Vec::new();let mut queries=Vec::new();
 for i in 0..size{let value=get.invoke_interface(Some(&matches),&[A::Int(i)])?.into_reference()?;text.push(encoded(vm,value.as_ref())?);let mut owned=false;for key in stored{owned|=vm.same(*key,value.as_ref())?;}aliases.push(owned.to_string());queries.push(vm.same(value.as_ref(),query)?.to_string());}
 let map_class=vm.load_class(&u("java.util.Map"),false)?;
 let map_size=method(vm,&map_class,"size","()I")?.prepare_public_interface()?;let before=map_size.invoke_interface(Some(map),&[])?.into_int()?;
 let marker=vm.new_string(&u("observer-added"))?;
 let mutable=match method(vm,list_class,"add","(Ljava/lang/Object;)Z")?.prepare_public_interface()?.invoke_interface(Some(&matches),&[A::Reference(Some(&marker))]){Ok(value)=>{value.into_boolean()?;"yes".to_owned()},Err(Error::Java(error))=>String::from_utf16(&vm.class_name(&vm.class_of(&error)?)?).unwrap(),Err(error)=>return Err(error)};
 let after=map_size.invoke_interface(Some(map),&[])?.into_int()?;
 println!("matching-{tag}|{size}|{}|{}|{}|{mutable}|{}",text.join(","),aliases.join(":"),queries.join(":"),before==after);Ok(())
}
fn matching_cases<'a>(vm:&'a Jvm,class:&JavaClass<'a>)->java2rust_jvm::Result<'a,()>{
 let options=vm.declared_constructor(class,&u("()V"))?.begin_birth()?.finish(&[])?;
 let field=vm.declared_field(class,&u("longOpts"),&u("Ljava/util/Map;"))?;assert!(!field.is_static()&&field.is_final());let map=field.get_reference(Some(&options))?.expect("live longOpts");
 let map_class=vm.load_class(&u("java.util.Map"),false)?;let put=method(vm,&map_class,"put","(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;")?.prepare_public_interface()?;let clear=method(vm,&map_class,"clear","()V")?.prepare_public_interface()?;
 let list_class=vm.load_class(&u("java.util.List"),false)?;
 let a=vm.new_string(&u("alpha"))?;let ab=vm.new_string(&u("alphabet"))?;let b=vm.new_string(&u("beta"))?;let high=vm.new_string(&[115,0xd800,120])?;let low=vm.new_string(&[0xdfff,122])?;
 let stored=[Some(&a),Some(&ab),Some(&b),Some(&high),Some(&low)];for key in stored{put.invoke_interface(Some(&map),&[A::Reference(key),A::Reference(None)])?.into_reference()?;}
 for (tag,units) in [("exact",u("alpha")),("prefix",u("alp")),("one-hyphen",u("-alpha")),("two-hyphens",u("--alpha")),("hyphen-prefix",u("--alp")),("empty-prefix",u("--")),("surrogate",vec![115,0xd800]),("missing",u("absent"))]{let query=vm.new_string(&units)?;matching(vm,class,&options,&map,&list_class,tag,Some(&query),&stored)?;}
 matching(vm,class,&options,&map,&list_class,"null-live",None,&stored)?;
 let integer=vm.load_class(&u("java.lang.Integer"),false)?;let dirty=method(vm,&integer,"valueOf","(I)Ljava/lang/Integer;")?.invoke_static(&[A::Int(7)])?.into_reference()?.unwrap();put.invoke_interface(Some(&map),&[A::Reference(Some(&dirty)),A::Reference(None)])?.into_reference()?;
 for(tag,value)in[("dirty-exact","alpha"),("dirty-prefix","absent")]{let query=vm.new_string(&u(value))?;matching(vm,class,&options,&map,&list_class,tag,Some(&query),&stored)?;}
 clear.invoke_interface(Some(&map),&[])?.into_void()?;put.invoke_interface(Some(&map),&[A::Reference(None),A::Reference(None)])?.into_reference()?;
 matching(vm,class,&options,&map,&list_class,"null-key-exact",None,&[None])?;let query=vm.new_string(&u("absent"))?;matching(vm,class,&options,&map,&list_class,"null-key-body",Some(&query),&[None])?;
 clear.invoke_interface(Some(&map),&[])?.into_void()?;matching(vm,class,&options,&map,&list_class,"empty-null",None,&[])?;Ok(())
}
fn raw_map<'a>(vm:&'a Jvm,class:&JavaClass<'a>,object:&JavaRef<'a>,name:&str)->java2rust_jvm::Result<'a,JavaRef<'a>>{Ok(vm.declared_field(class,&u(name),&u("Ljava/util/Map;"))?.get_reference(Some(object))?.expect("actual map"))}
fn interface<'a>(vm:&'a Jvm,owner:&str,name:&str,desc:&str)->java2rust_jvm::Result<'a,Method<'a>>{method(vm,&vm.load_class(&u(owner),false)?,name,desc)?.prepare_public_interface()}
fn collection_size<'a>(vm:&'a Jvm,object:&JavaRef<'a>)->java2rust_jvm::Result<'a,i32>{interface(vm,"java.util.Collection","size","()I")?.invoke_interface(Some(object),&[])?.into_int()}
fn collection_has<'a>(vm:&'a Jvm,object:&JavaRef<'a>,value:&JavaRef<'a>)->java2rust_jvm::Result<'a,bool>{interface(vm,"java.util.Collection","contains","(Ljava/lang/Object;)Z")?.invoke_interface(Some(object),&[A::Reference(Some(value))])?.into_boolean()}
fn ordered<'a>(vm:&'a Jvm,object:&JavaRef<'a>,expected:&[&JavaRef<'a>])->java2rust_jvm::Result<'a,bool>{let array=interface(vm,"java.util.Collection","toArray","()[Ljava/lang/Object;")?.invoke_interface(Some(object),&[])?.into_reference()?.expect("observer array");if vm.array_length(Some(&array))?!=expected.len() as i32{return Ok(false)}for(i,value)in expected.iter().enumerate(){if !vm.same(vm.object_array_get(Some(&array),i as i32)?.as_ref(),Some(value))?{return Ok(false)}}Ok(true)}
fn group_option<'a>(vm:&'a Jvm,class:&JavaClass<'a>,opt:Option<&str>,long:Option<&[u16]>)->java2rust_jvm::Result<'a,JavaRef<'a>>{let opt=opt.map(|s|vm.new_string(&u(s))).transpose()?;let long=long.map(|s|vm.new_string(s)).transpose()?;let b=method(vm,class,"builder","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;")?.invoke_static(&[A::Reference(opt.as_ref())])?.into_reference()?.expect("builder");let bc=vm.class_of(&b)?;method(vm,&bc,"longOpt","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;")?.invoke_virtual(Some(&b),&[A::Reference(long.as_ref())])?.into_reference()?;method(vm,&bc,"required","(Z)Lorg/apache/commons/cli/Option$Builder;")?.invoke_virtual(Some(&b),&[A::Boolean(true)])?.into_reference()?;Ok(method(vm,&bc,"build","()Lorg/apache/commons/cli/Option;")?.invoke_virtual(Some(&b),&[])?.into_reference()?.expect("option"))}
fn add_group<'a>(vm:&'a Jvm,class:&JavaClass<'a>,options:&JavaRef<'a>,group:Option<&JavaRef<'a>>)->java2rust_jvm::Result<'a,String>{match method(vm,class,"addOptionGroup","(Lorg/apache/commons/cli/OptionGroup;)Lorg/apache/commons/cli/Options;")?.invoke_virtual(Some(options),&[A::Reference(group)]){Ok(v)=>Ok(if vm.same(v.into_reference()?.as_ref(),Some(options))?{"same"}else{"wrong"}.into()),Err(Error::Java(e))=>Ok(String::from_utf16(&vm.class_name(&vm.class_of(&e)?)?).unwrap()),Err(e)=>Err(e)}}
fn group_cases<'a>(vm:&'a Jvm,oc:&JavaClass<'a>,gc:&JavaClass<'a>,option:&JavaClass<'a>)->java2rust_jvm::Result<'a,()>{
 let oc_new=vm.declared_constructor(oc,&u("()V"))?;let gc_new=vm.declared_constructor(gc,&u("()V"))?;let options=oc_new.begin_birth()?.finish(&[])?;let group=gc_new.begin_birth()?.finish(&[])?;let set=method(vm,gc,"setRequired","(Z)V")?;set.invoke_virtual(Some(&group),&[A::Boolean(true)])?.into_void()?;
 let a=group_option(vm,option,Some("ga"),Some(&u("long-a")))?;let b=group_option(vm,option,None,Some(&[108,111,110,103,0xd800]))?;let seed=raw_map(vm,gc,&group,"optionMap")?;let shorts=raw_map(vm,oc,&options,"shortOpts")?;let longs=raw_map(vm,oc,&options,"longOpts")?;let groups=raw_map(vm,oc,&options,"optionGroups")?;let rf=vm.declared_field(oc,&u("requiredOpts"),&u("Ljava/util/List;"))?;let required=rf.get_reference(Some(&options))?.expect("required");
 let put=interface(vm,"java.util.Map","put","(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;")?;let get=interface(vm,"java.util.Map","get","(Ljava/lang/Object;)Ljava/lang/Object;")?;let size=interface(vm,"java.util.Map","size","()I")?;
 for(k,v)in[("unrelated1",&a),("unrelated2",&b)]{put.invoke_interface(Some(&seed),&[A::Reference(Some(&vm.new_string(&u(k))?)),A::Reference(Some(v))])?.into_reference()?;}let live=getter_ref(vm,gc,&group,"getOptions","()Ljava/util/Collection;")?.unwrap();
 let result=add_group(vm,oc,&options,Some(&group))?;let req=method(vm,option,"isRequired","()Z")?;let mut aliases=Vec::new();for(map,key,value)in[(&shorts,u("ga"),&a),(&shorts,vec![108,111,110,103,0xd800],&b),(&longs,u("long-a"),&a),(&longs,vec![108,111,110,103,0xd800],&b),(&groups,u("ga"),&group),(&groups,vec![108,111,110,103,0xd800],&group)]{aliases.push(vm.same(get.invoke_interface(Some(map),&[A::Reference(Some(&vm.new_string(&key)?))])?.into_reference()?.as_ref(),Some(value))?.to_string());}
 println!("group-required|{result}|{}:{}:{}|{}|{}",method(vm,gc,"isRequired","()Z")?.invoke_virtual(Some(&group),&[])?.into_boolean()?,req.invoke_virtual(Some(&a),&[])?.into_boolean()?,req.invoke_virtual(Some(&b),&[])?.into_boolean()?,aliases.join(":"),ordered(vm,&required,&[&group])?);
 let result=add_group(vm,oc,&options,Some(&group))?;println!("group-repeat|{result}|{}|{}:{}",ordered(vm,&required,&[&group,&group])?,size.invoke_interface(Some(&shorts),&[])?.into_int()?,size.invoke_interface(Some(&groups),&[])?.into_int()?);
 let option_groups=method(vm,oc,"getOptionGroups","()Ljava/util/Collection;")?;let option_values=method(vm,oc,"getOptions","()Ljava/util/Collection;")?;let help=method(vm,oc,"helpOptions","()Ljava/util/List;")?;
 let gs=option_groups.invoke_virtual(Some(&options),&[])?.into_reference()?.unwrap();let gs2=option_groups.invoke_virtual(Some(&options),&[])?.into_reference()?.unwrap();let os=option_values.invoke_virtual(Some(&options),&[])?.into_reference()?.unwrap();let os2=option_values.invoke_virtual(Some(&options),&[])?.into_reference()?.unwrap();let hs=help.invoke_virtual(Some(&options),&[])?.into_reference()?.unwrap();let hs2=help.invoke_virtual(Some(&options),&[])?.into_reference()?.unwrap();let add=interface(vm,"java.util.Collection","add","(Ljava/lang/Object;)Z")?;
 let readonly=match add.invoke_interface(Some(&os),&[A::Reference(Some(&a))]){Ok(_)=>"bad".into(),Err(Error::Java(e))=>String::from_utf16(&vm.class_name(&vm.class_of(&e)?)?).unwrap(),Err(e)=>return Err(e)};
 println!("group-copies|{}:{}:{}|{}:{}|{}:{}|{readonly}",collection_size(vm,&gs)?,collection_has(vm,&gs,&group)?,!vm.same(Some(&gs),Some(&gs2))?,ordered(vm,&os,&[&a,&b])?,!vm.same(Some(&os),Some(&os2))?,ordered(vm,&hs,&[&a,&b])?,!vm.same(Some(&hs),Some(&hs2))?);
 add.invoke_interface(Some(&hs),&[A::Reference(Some(&a))])?.into_boolean()?;println!("group-copy-mutable|{}|{}",ordered(vm,&hs,&[&a,&b,&a])?,size.invoke_interface(Some(&shorts),&[])?.into_int()?);
 let c=group_option(vm,option,Some("gc"),None)?;put.invoke_interface(Some(&seed),&[A::Reference(Some(&vm.new_string(&u("third"))?)),A::Reference(Some(&c))])?.into_reference()?;println!("group-live-view|{}|{}|{}",ordered(vm,&live,&[&a,&b,&c])?,size.invoke_interface(Some(&shorts),&[])?.into_int()?,ordered(vm,&os,&[&a,&b])?);
 let result=add_group(vm,oc,&options,Some(&group))?;println!("group-live-add|{result}|{}|{}|{}",req.invoke_virtual(Some(&c),&[])?.into_boolean()?,ordered(vm,&required,&[&group,&group,&group])?,ordered(vm,option_values.invoke_virtual(Some(&options),&[])?.into_reference()?.as_ref().unwrap(),&[&a,&b,&c])?);
 let later=gc_new.begin_birth()?.finish(&[])?;let d=group_option(vm,option,Some("gd"),None)?;put.invoke_interface(Some(&raw_map(vm,gc,&later,"optionMap")?),&[A::Reference(Some(&vm.new_string(&u("different"))?)),A::Reference(Some(&d))])?.into_reference()?;let result=add_group(vm,oc,&options,Some(&later))?;let current=option_groups.invoke_virtual(Some(&options),&[])?.into_reference()?.unwrap();
 println!("group-snapshots|{result}|{}:{}:{}|{}:{}:{}|{}:{}:{}",collection_size(vm,&gs)?,collection_has(vm,&gs,&group)?,collection_has(vm,&gs,&later)?,collection_size(vm,&current)?,collection_has(vm,&current,&group)?,collection_has(vm,&current,&later)?,ordered(vm,&os,&[&a,&b])?,ordered(vm,option_values.invoke_virtual(Some(&options),&[])?.into_reference()?.as_ref().unwrap(),&[&a,&b,&c,&d])?,ordered(vm,&hs,&[&a,&b,&a])?);
 println!("group-header-aliases|{}:{}:{}:{}:{}",vm.same(Some(&shorts),Some(&raw_map(vm,oc,&options,"shortOpts")?))?,vm.same(Some(&longs),Some(&raw_map(vm,oc,&options,"longOpts")?))?,vm.same(Some(&groups),Some(&raw_map(vm,oc,&options,"optionGroups")?))?,vm.same(Some(&required),rf.get_reference(Some(&options))?.as_ref())?,vm.same(Some(&seed),Some(&raw_map(vm,gc,&group,"optionMap")?))?);
 let repeated=oc_new.begin_birth()?.finish(&[])?;let repeat=gc_new.begin_birth()?.finish(&[])?;let e=group_option(vm,option,Some("ge"),None)?;let repeat_seed=raw_map(vm,gc,&repeat,"optionMap")?;for key in ["one","two"]{put.invoke_interface(Some(&repeat_seed),&[A::Reference(Some(&vm.new_string(&u(key))?)),A::Reference(Some(&e))])?.into_reference()?;}let result=add_group(vm,oc,&repeated,Some(&repeat))?;println!("group-duplicate|{result}|{}|{}|{}",req.invoke_virtual(Some(&e),&[])?.into_boolean()?,ordered(vm,option_values.invoke_virtual(Some(&repeated),&[])?.into_reference()?.as_ref().unwrap(),&[&e])?,collection_size(vm,option_groups.invoke_virtual(Some(&repeated),&[])?.into_reference()?.as_ref().unwrap())?);
 for required_flag in [true,false]{let empty=oc_new.begin_birth()?.finish(&[])?;let eg=gc_new.begin_birth()?.finish(&[])?;set.invoke_virtual(Some(&eg),&[A::Boolean(required_flag)])?.into_void()?;let result=add_group(vm,oc,&empty,Some(&eg))?;println!("group-empty-{required_flag}|{result}|{}:{}",collection_size(vm,rf.get_reference(Some(&empty))?.as_ref().unwrap())?,collection_size(vm,option_values.invoke_virtual(Some(&empty),&[])?.into_reference()?.as_ref().unwrap())?);}
 let null_target=oc_new.begin_birth()?.finish(&[])?;let result=add_group(vm,oc,&null_target,None)?;println!("group-null|{result}|{}:{}",collection_size(vm,option_values.invoke_virtual(Some(&null_target),&[])?.into_reference()?.as_ref().unwrap())?,collection_size(vm,rf.get_reference(Some(&null_target))?.as_ref().unwrap())?);
 for dirty in [false,true]{let partial=oc_new.begin_birth()?.finish(&[])?;let bad=gc_new.begin_birth()?.finish(&[])?;set.invoke_virtual(Some(&bad),&[A::Boolean(true)])?.into_void()?;let first=group_option(vm,option,Some("gp"),None)?;let bad_seed=raw_map(vm,gc,&bad,"optionMap")?;put.invoke_interface(Some(&bad_seed),&[A::Reference(Some(&vm.new_string(&u("first"))?)),A::Reference(Some(&first))])?.into_reference()?;let pollution=if dirty{let ic=vm.load_class(&u("java.lang.Integer"),false)?;method(vm,&ic,"valueOf","(I)Ljava/lang/Integer;")?.invoke_static(&[A::Int(7)])?.into_reference()?}else{None};put.invoke_interface(Some(&bad_seed),&[A::Reference(Some(&vm.new_string(&u("second"))?)),A::Reference(pollution.as_ref())])?.into_reference()?;let result=add_group(vm,oc,&partial,Some(&bad))?;println!("group-partial-{dirty}|{result}|{}|{}|{}|{}",req.invoke_virtual(Some(&first),&[])?.into_boolean()?,ordered(vm,option_values.invoke_virtual(Some(&partial),&[])?.into_reference()?.as_ref().unwrap(),&[&first])?,ordered(vm,rf.get_reference(Some(&partial))?.as_ref().unwrap(),&[&bad])?,vm.same(get.invoke_interface(Some(&raw_map(vm,oc,&partial,"optionGroups")?),&[A::Reference(Some(&vm.new_string(&u("gp"))?))])?.into_reference()?.as_ref(),Some(&bad))?);}
 Ok(())
}
fn required_cases<'a>(vm:&'a Jvm,oc:&JavaClass<'a>,option:&JavaClass<'a>)->java2rust_jvm::Result<'a,()>{
 let options=vm.declared_constructor(oc,&u("()V"))?.begin_birth()?.finish(&[])?;let first=group_option(vm,option,Some("rk"),Some(&u("old-long")))?;let other=group_option(vm,option,Some("sk"),None)?;let replacement=group_option(vm,option,Some("rk"),Some(&u("new-long")))?;
 let required=vm.declared_field(oc,&u("requiredOpts"),&u("Ljava/util/List;"))?.get_reference(Some(&options))?.unwrap();let shorts=raw_map(vm,oc,&options,"shortOpts")?;let longs=raw_map(vm,oc,&options,"longOpts")?;let add=method(vm,oc,"addOption","(Lorg/apache/commons/cli/Option;)Lorg/apache/commons/cli/Options;")?;let req=method(vm,option,"isRequired","()Z")?;let key=method(vm,option,"getKey","()Ljava/lang/String;")?;let first_key=key.invoke_virtual(Some(&first),&[])?.into_reference()?.unwrap();let other_key=key.invoke_virtual(Some(&other),&[])?.into_reference()?.unwrap();let replacement_key=key.invoke_virtual(Some(&replacement),&[])?.into_reference()?.unwrap();let get=interface(vm,"java.util.Map","get","(Ljava/lang/Object;)Ljava/lang/Object;")?;
 let same=vm.same(add.invoke_virtual(Some(&options),&[A::Reference(Some(&first))])?.into_reference()?.as_ref(),Some(&options))?;let s=get.invoke_interface(Some(&shorts),&[A::Reference(Some(&first_key))])?.into_reference()?;let l=get.invoke_interface(Some(&longs),&[A::Reference(Some(&vm.new_string(&u("old-long"))?))])?.into_reference()?;println!("required-add-first|{same}|{}|{}:{}|{}:{}",req.invoke_virtual(Some(&first),&[])?.into_boolean()?,collection_size(vm,&required)?,ordered(vm,&required,&[&first_key])?,vm.same(s.as_ref(),Some(&first))?,vm.same(l.as_ref(),Some(&first))?);
 let same=vm.same(add.invoke_virtual(Some(&options),&[A::Reference(Some(&other))])?.into_reference()?.as_ref(),Some(&options))?;let s=get.invoke_interface(Some(&shorts),&[A::Reference(Some(&first_key))])?.into_reference()?;let t=get.invoke_interface(Some(&shorts),&[A::Reference(Some(&other_key))])?.into_reference()?;println!("required-add-other|{same}|{}:{}|{}:{}|{}:{}",req.invoke_virtual(Some(&first),&[])?.into_boolean()?,req.invoke_virtual(Some(&other),&[])?.into_boolean()?,collection_size(vm,&required)?,ordered(vm,&required,&[&first_key,&other_key])?,vm.same(s.as_ref(),Some(&first))?,vm.same(t.as_ref(),Some(&other))?);
 let same=vm.same(add.invoke_virtual(Some(&options),&[A::Reference(Some(&replacement))])?.into_reference()?.as_ref(),Some(&options))?;let mut aliases=Vec::new();for(map,k,value)in[(&shorts,&replacement_key,&replacement),(&shorts,&other_key,&other),(&longs,&vm.new_string(&u("old-long"))?,&first),(&longs,&vm.new_string(&u("new-long"))?,&replacement)]{aliases.push(vm.same(get.invoke_interface(Some(map),&[A::Reference(Some(k))])?.into_reference()?.as_ref(),Some(value))?.to_string());}println!("required-add-replace|{same}|{}:{}:{}|{}:{}|{}|{}",req.invoke_virtual(Some(&first),&[])?.into_boolean()?,req.invoke_virtual(Some(&other),&[])?.into_boolean()?,req.invoke_virtual(Some(&replacement),&[])?.into_boolean()?,collection_size(vm,&required)?,ordered(vm,&required,&[&other_key,&replacement_key])?,aliases.join(":"),!vm.same(Some(&first_key),Some(&replacement_key))?);Ok(())
}
fn observer_list<'a>(vm:&'a Jvm,values:&[Option<&JavaRef<'a>>])->java2rust_jvm::Result<'a,JavaRef<'a>>{
 let class=vm.load_class(&u("java.util.ArrayList"),false)?;let list=vm.declared_constructor(&class,&u("()V"))?.begin_birth()?.finish(&[])?;
 let add=method(vm,&class,"add","(Ljava/lang/Object;)Z")?;for value in values{add.invoke_virtual(Some(&list),&[A::Reference(*value)])?.into_boolean()?;}Ok(list)
}
fn ambiguous_cases<'a>(vm:&'a Jvm,class:&JavaClass<'a>,unrecognized:&JavaClass<'a>)->java2rust_jvm::Result<'a,()>{
 let ctor=vm.declared_constructor(class,&u("(Ljava/lang/String;Ljava/util/Collection;)V"))?;
 let matching=method(vm,class,"getMatchingOptions","()Ljava/util/Collection;")?;let option_getter=method(vm,unrecognized,"getOption","()Ljava/lang/String;")?;
 let throwable=vm.load_class(&u("java.lang.Throwable"),false)?;let get_message=method(vm,&throwable,"getMessage","()Ljava/lang/String;")?;
 let option=vm.new_string(&[97,108,0xdfff])?;let alpha=vm.new_string(&u("alpha"))?;let high=vm.new_string(&[97,0xd800])?;let beta=vm.new_string(&u("beta"))?;
 let matches=observer_list(vm,&[Some(&alpha),Some(&high),Some(&beta)])?;
 let error=ctor.begin_birth()?.finish(&[A::Reference(Some(&option)),A::Reference(Some(&matches))])?;
 let message=get_message.invoke_virtual(Some(&error),&[])?.into_reference()?;
 println!("ambiguous-order|{}|{}:{}",encoded(vm,message.as_ref())?,vm.same(option_getter.invoke_virtual(Some(&error),&[])?.into_reference()?.as_ref(),Some(&option))?,vm.same(matching.invoke_virtual(Some(&error),&[])?.into_reference()?.as_ref(),Some(&matches))?);
 let later=vm.new_string(&u("later"))?;interface(vm,"java.util.Collection","add","(Ljava/lang/Object;)Z")?.invoke_interface(Some(&matches),&[A::Reference(Some(&later))])?.into_boolean()?;
 let unchanged=get_message.invoke_virtual(Some(&error),&[])?.into_reference()?;
 let matching_alias=matching.invoke_virtual(Some(&error),&[])?.into_reference()?.expect("retained matches");
 println!("ambiguous-mutate|{}|{}|{}",collection_size(vm,&matching_alias)?,vm.same(unchanged.as_ref(),message.as_ref())?,encoded(vm,unchanged.as_ref())?);
 let empty=observer_list(vm,&[])?;let empty_error=ctor.begin_birth()?.finish(&[A::Reference(Some(&option)),A::Reference(Some(&empty))])?;
 println!("ambiguous-empty|{}",encoded(vm,get_message.invoke_virtual(Some(&empty_error),&[])?.into_reference()?.as_ref())?);
 let null_error=ctor.begin_birth()?.finish(&[A::Reference(None),A::Reference(Some(&empty))])?;
 println!("ambiguous-null-option|{}|{}:{}",encoded(vm,get_message.invoke_virtual(Some(&null_error),&[])?.into_reference()?.as_ref())?,option_getter.invoke_virtual(Some(&null_error),&[])?.into_reference()?.is_none(),vm.same(matching.invoke_virtual(Some(&null_error),&[])?.into_reference()?.as_ref(),Some(&empty))?);
 let integer=vm.load_class(&u("java.lang.Integer"),false)?;let wrong=method(vm,&integer,"valueOf","(I)Ljava/lang/Integer;")?.invoke_static(&[A::Int(7)])?.into_reference()?.unwrap();let dirty=observer_list(vm,&[Some(&wrong)])?;
 for(tag,values,expected)in[("null-matches",None,"java.lang.NullPointerException"),("dirty",Some(&dirty),"java.lang.ClassCastException")]{
  match ctor.begin_birth()?.finish(&[A::Reference(Some(&option)),A::Reference(values)]){Err(Error::Java(error))=>{let actual=vm.class_name(&vm.class_of(&error)?)?;assert_eq!(actual,u(expected));println!("ambiguous-{tag}|err|{}",String::from_utf16(&actual).unwrap());},Err(host)=>return Err(host),Ok(_)=>panic!("expected actual constructor error")}
 }
 let x=vm.new_string(&u("x"))?;let nulls=observer_list(vm,&[None,Some(&x)])?;let null_element=ctor.begin_birth()?.finish(&[A::Reference(Some(&option)),A::Reference(Some(&nulls))])?;
 println!("ambiguous-null-element|{}",encoded(vm,get_message.invoke_virtual(Some(&null_element),&[])?.into_reference()?.as_ref())?);Ok(())
}
fn exception_cases<'a>(vm:&'a Jvm,option:&JavaClass<'a>,group_class:&JavaClass<'a>,already:&JavaClass<'a>,missing:&JavaClass<'a>)->java2rust_jvm::Result<'a,()>{
 let option_ctor=vm.declared_constructor(option,&u("(Ljava/lang/String;Ljava/lang/String;)V"))?;let desc=vm.new_string(&[100,101,115,99,0xd800])?;let one=vm.new_string(&u("one"))?;let two=vm.new_string(&u("two"))?;
 let first=option_ctor.begin_birth()?.finish(&[A::Reference(Some(&one)),A::Reference(Some(&desc))])?;let second=option_ctor.begin_birth()?.finish(&[A::Reference(Some(&two)),A::Reference(Some(&desc))])?;
 let group=vm.declared_constructor(group_class,&u("()V"))?.begin_birth()?.finish(&[])?;let seed=raw_map(vm,group_class,&group,"optionMap")?;let put=interface(vm,"java.util.Map","put","(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;")?;
 let key=method(vm,option,"getKey","()Ljava/lang/String;")?;let first_key=key.invoke_virtual(Some(&first),&[])?.into_reference()?.unwrap();let second_key=key.invoke_virtual(Some(&second),&[])?.into_reference()?.unwrap();
 for(k,value)in[(&first_key,&first),(&second_key,&second)]{put.invoke_interface(Some(&seed),&[A::Reference(Some(k)),A::Reference(Some(value))])?.into_reference()?;}
 let selected=method(vm,group_class,"getSelected","()Ljava/lang/String;")?;let set=method(vm,group_class,"setSelected","(Lorg/apache/commons/cli/Option;)V")?;
 set.invoke_virtual(Some(&group),&[A::Reference(Some(&first))])?.into_void()?;set.invoke_virtual(Some(&group),&[A::Reference(Some(&first))])?.into_void()?;
 let throwable=vm.load_class(&u("java.lang.Throwable"),false)?;let message_getter=method(vm,&throwable,"getMessage","()Ljava/lang/String;")?;
 let get_option=method(vm,already,"getOption","()Lorg/apache/commons/cli/Option;")?;let get_group=method(vm,already,"getOptionGroup","()Lorg/apache/commons/cli/OptionGroup;")?;
 let thrown=match set.invoke_virtual(Some(&group),&[A::Reference(Some(&second))]){Err(Error::Java(error))=>error,Err(error)=>return Err(error),Ok(_)=>panic!("expected actualAlreadySelected")};assert_eq!(vm.class_name(&vm.class_of(&thrown)?)?,u("org.apache.commons.cli.AlreadySelectedException"));
 println!("already-selected|{}|{}:{}:{}",encoded(vm,message_getter.invoke_virtual(Some(&thrown),&[])?.into_reference()?.as_ref())?,vm.same(get_group.invoke_virtual(Some(&thrown),&[])?.into_reference()?.as_ref(),Some(&group))?,vm.same(get_option.invoke_virtual(Some(&thrown),&[])?.into_reference()?.as_ref(),Some(&second))?,vm.same(selected.invoke_virtual(Some(&group),&[])?.into_reference()?.as_ref(),Some(&first_key))?);
 set.invoke_virtual(Some(&group),&[A::Reference(None)])?.into_void()?;let reset=selected.invoke_virtual(Some(&group),&[])?.into_reference()?.is_none();set.invoke_virtual(Some(&group),&[A::Reference(Some(&second))])?.into_void()?;println!("already-reset|{reset}:{}",vm.same(selected.invoke_virtual(Some(&group),&[])?.into_reference()?.as_ref(),Some(&second_key))?);
 let detail=vm.new_string(&[100,0xd800])?;let direct=vm.declared_constructor(already,&u("(Ljava/lang/String;)V"))?.begin_birth()?.finish(&[A::Reference(Some(&detail))])?;let actual=message_getter.invoke_virtual(Some(&direct),&[])?.into_reference()?;
 println!("already-message|{}|{}:{}:{}",encoded(vm,actual.as_ref())?,vm.same(actual.as_ref(),Some(&detail))?,get_option.invoke_virtual(Some(&direct),&[])?.into_reference()?.is_none(),get_group.invoke_virtual(Some(&direct),&[])?.into_reference()?.is_none());
 let ctor=vm.declared_constructor(already,&u("(Lorg/apache/commons/cli/OptionGroup;Lorg/apache/commons/cli/Option;)V"))?;
 for(tag,g,o)in[("null-group",None,Some(&second)),("null-option",Some(&group),None)]{match ctor.begin_birth()?.finish(&[A::Reference(g),A::Reference(o)]){Err(Error::Java(error))=>{let actual=vm.class_name(&vm.class_of(&error)?)?;assert_eq!(actual,u("java.lang.NullPointerException"));println!("already-{tag}|err|{}",String::from_utf16(&actual).unwrap());},Err(error)=>return Err(error),Ok(_)=>panic!("expected originalctorNPE")}}
 let ctor=vm.declared_constructor(missing,&u("(Ljava/util/List;)V"))?;let get_missing=method(vm,missing,"getMissingOptions","()Ljava/util/List;")?;
 let r=vm.new_string(&[114,0xd800])?;let one=observer_list(vm,&[Some(&r)])?;let single=ctor.begin_birth()?.finish(&[A::Reference(Some(&one))])?;println!("missing-one|{}|{}",encoded(vm,message_getter.invoke_virtual(Some(&single),&[])?.into_reference()?.as_ref())?,vm.same(get_missing.invoke_virtual(Some(&single),&[])?.into_reference()?.as_ref(),Some(&one))?);
 let key=vm.new_string(&u("key"))?;let integer=vm.load_class(&u("java.lang.Integer"),false)?;let seven=method(vm,&integer,"valueOf","(I)Ljava/lang/Integer;")?.invoke_static(&[A::Int(7)])?.into_reference()?.unwrap();let mixed=observer_list(vm,&[Some(&key),Some(&seven),None,Some(&group)])?;
 let error=ctor.begin_birth()?.finish(&[A::Reference(Some(&mixed))])?;let message=message_getter.invoke_virtual(Some(&error),&[])?.into_reference()?;println!("missing-mixed|{}|{}",encoded(vm,message.as_ref())?,vm.same(get_missing.invoke_virtual(Some(&error),&[])?.into_reference()?.as_ref(),Some(&mixed))?);
 let later=vm.new_string(&u("later"))?;interface(vm,"java.util.Collection","add","(Ljava/lang/Object;)Z")?.invoke_interface(Some(&mixed),&[A::Reference(Some(&later))])?.into_boolean()?;let actual=message_getter.invoke_virtual(Some(&error),&[])?.into_reference()?;let view=get_missing.invoke_virtual(Some(&error),&[])?.into_reference()?.unwrap();println!("missing-mutate|{}|{}|{}",collection_size(vm,&view)?,vm.same(actual.as_ref(),message.as_ref())?,encoded(vm,actual.as_ref())?);
 match ctor.begin_birth()?.finish(&[A::Reference(None)]){Err(Error::Java(error))=>{let actual=vm.class_name(&vm.class_of(&error)?)?;assert_eq!(actual,u("java.lang.NullPointerException"));println!("missing-null-list|err|{}",String::from_utf16(&actual).unwrap());},Err(error)=>return Err(error),Ok(_)=>panic!("expected originalmissingNPE")}
 let supplied=vm.declared_constructor(missing,&u("(Ljava/lang/String;)V"))?.begin_birth()?.finish(&[A::Reference(Some(&detail))])?;let actual=message_getter.invoke_virtual(Some(&supplied),&[])?.into_reference()?;println!("missing-message|{}|{}:{}",encoded(vm,actual.as_ref())?,vm.same(actual.as_ref(),Some(&detail))?,get_missing.invoke_virtual(Some(&supplied),&[])?.into_reference()?.is_none());
 let empty=observer_list(vm,&[])?;let error=ctor.begin_birth()?.finish(&[A::Reference(Some(&empty))])?;println!("missing-empty|{}",encoded(vm,message_getter.invoke_virtual(Some(&error),&[])?.into_reference()?.as_ref())?);Ok(())
}
pub fn run(){let mut vm=Jvm::start("",true).unwrap();{let absent=vm.load_class(&u("org.apache.commons.cli.Option"),false);assert!(matches!(absent,Err(Error::Java(_))));}
 with_selected_jvm_callbacks(&vm,|context|{
  let option=context._definitions.classes.get("org.apache.commons.cli.Option").expect("exact SOURCE definition");let class=option.class();
  let mut ctors=Vec::new();for d in ["(Ljava/lang/String;ZLjava/lang/String;)V","(Ljava/lang/String;Ljava/lang/String;)V","(Ljava/lang/String;Ljava/lang/String;ZLjava/lang/String;)V"]{ctors.push(vm.declared_constructor(class,&u(d))?);}
  let mut strings=Vec::new();for name in ["getOpt","getLongOpt","getDescription","getArgName"]{strings.push(method(&vm,class,name,"()Ljava/lang/String;")?);}
  let mut bools=Vec::new();for name in ["hasArg","hasArgs","hasLongOpt","hasOptionalArg","isRequired"]{bools.push(method(&vm,class,name,"()Z")?);}
  let class_class=vm.load_class(&u("java.lang.Class"),false)?;
  let m=Methods{strings,args:method(&vm,class,"getArgs","()I")?,sep:method(&vm,class,"getValueSeparator","()C")?,bools,type_:method(&vm,class,"getType","()Ljava/lang/Object;")?,class_name:method(&vm,&class_class,"getName","()Ljava/lang/String;")?,string_class:vm.load_class(&u("java.lang.String"),false)?};
  let desc=vm.new_string(&[100,101,115,99,0xd800])?;let long=vm.new_string(&[108,111,110,103,0xdfff])?;
  let inputs=vec![None,Some(vec![]),Some(vec![63]),Some(vec![64]),Some(vec![45]),Some(vec![97]),Some(vec![55]),Some(vec![97,45,98]),Some(vec![97,46,98]),Some(vec![0xd800]),Some(vec![97,0x0301]),Some(vec![0x0301])];
  for (i,input) in inputs.iter().enumerate(){for mode in 0..3{emit(&vm,&ctors,&m,&desc,&long,&format!("base{i}"),mode,input.clone(),i%2==0)?;}}
  let validator=context._definitions.classes.get("org.apache.commons.cli.OptionValidator").expect("exact validator");let options=vm.declared_field(validator.class(),&u("ADDITIONAL_OPTION_CHARS"),&u("[C"))?;let longs=vm.declared_field(validator.class(),&u("ADDITIONAL_LONG_CHARS"),&u("[C"))?;assert!(options.is_static()&&options.is_final()&&longs.is_static()&&longs.is_final());
  let a=options.get_static()?.into_reference()?.expect("array");let b=longs.get_static()?.into_reference()?.expect("array");let a2=options.get_static()?.into_reference()?.unwrap();let b2=longs.get_static()?.into_reference()?.unwrap();println!("arrays|{}:{}",vm.same(Some(&a),Some(&a2))?,vm.same(Some(&b),Some(&b2))?);
  vm.char_array_set(Some(&a),0,33)?;vm.char_array_set(Some(&b),0,46)?;
  for (tag,mode,input,arg) in [("mutated0",0,vec![33],false),("mutated1",1,vec![63],false),("mutated2",2,vec![97,46],true),("mutated3",0,vec![97,45],false)]{emit(&vm,&ctors,&m,&desc,&long,tag,mode,Some(input),arg)?;}
  vm.char_array_set(Some(&a),0,63)?;vm.char_array_set(Some(&b),0,45)?;emit(&vm,&ctors,&m,&desc,&long,"restored0",0,Some(vec![33]),false)?;emit(&vm,&ctors,&m,&desc,&long,"restored1",2,Some(vec![97,45]),true)?;
  let sep=ctors[1].begin_birth()?.finish(&[A::Reference(Some(&vm.new_string(&u("sep"))?)),A::Reference(Some(&desc))])?;let setter=method(&vm,class,"setValueSeparator","(C)V")?;for value in [61u16,0xdfff]{setter.invoke_virtual(Some(&sep),&[A::Char(value)])?.into_void()?;println!("separator|{:04x}",m.sep.invoke_virtual(Some(&sep),&[])?.into_char()?);}
  builders(&vm,class,&m,&desc,&long)?;
  stateful(&vm,class)?;
  matching_cases(&vm,context._definitions.classes.get("org.apache.commons.cli.Options").expect("exact Options").class())?;
  group_cases(&vm,context._definitions.classes.get("org.apache.commons.cli.Options").unwrap().class(),context._definitions.classes.get("org.apache.commons.cli.OptionGroup").unwrap().class(),class)?;
  required_cases(&vm,context._definitions.classes.get("org.apache.commons.cli.Options").unwrap().class(),class)?;
  ambiguous_cases(&vm,context._definitions.classes.get("org.apache.commons.cli.AmbiguousOptionException").unwrap().class(),context._definitions.classes.get("org.apache.commons.cli.UnrecognizedOptionException").unwrap().class())?;
  exception_cases(&vm,class,context._definitions.classes.get("org.apache.commons.cli.OptionGroup").unwrap().class(),context._definitions.classes.get("org.apache.commons.cli.AlreadySelectedException").unwrap().class(),context._definitions.classes.get("org.apache.commons.cli.MissingOptionException").unwrap().class())?;
  Ok(())
 }).unwrap();vm.close().unwrap();}
}
fn main(){probe_local::run()}
