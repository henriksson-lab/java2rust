//! Selected calls on an already proved native Spliterator view.
//! This does not grant SOURCE provider, allocation, or item-write authority.
use crate::expr_shape::{ExprShapeContext, ShapeEnv};
use crate::java_ir::{CallKind, Expr, JavaType, PrimitiveType};
use crate::java_spliterator_shape::{NativeSpliteratorKind, native_view_protocol_shapes_for_slot};
use crate::slot_shape::{BorrowTarget, DispatchShape, OwnershipShape, RustSlotShape, ViewShape};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operation { Advance, Bulk, Split, Estimate, Characteristics, ExactSize, HasCharacteristics, Comparator }
impl Operation {
    pub(crate) fn for_call(name:&str,arity:usize)->Option<Self>{
        Some(match (name,arity) {
            ("tryAdvance"|"try_advance",1)=>Self::Advance,
            ("forEachRemaining"|"for_each_remaining",1)=>Self::Bulk,
            ("trySplit"|"try_split",0)=>Self::Split,
            ("estimateSize"|"estimate_size",0)=>Self::Estimate,
            ("characteristics",0)=>Self::Characteristics,
            ("getExactSizeIfKnown"|"get_exact_size_if_known",0)=>Self::ExactSize,
            ("hasCharacteristics"|"has_characteristics",1)=>Self::HasCharacteristics,
            ("getComparator"|"get_comparator",0)=>Self::Comparator,
            _=>return None,
        })
    }
    pub(crate) fn java_name(self)->&'static str { match self {
        Self::Advance=>"tryAdvance",Self::Bulk=>"forEachRemaining",Self::Split=>"trySplit",Self::Estimate=>"estimateSize",Self::Characteristics=>"characteristics",Self::ExactSize=>"getExactSizeIfKnown",Self::HasCharacteristics=>"hasCharacteristics",Self::Comparator=>"getComparator",
    }}
    pub(crate) fn runtime_method(self)->&'static str {match self {
        Self::Advance=>"try_advance_result",Self::Bulk=>"for_each_remaining_result",Self::Split=>"try_split_result",Self::Estimate=>"estimate_size_result",Self::Characteristics=>"characteristics_result",Self::ExactSize=>"exact_size_if_known_result",Self::HasCharacteristics=>"has_characteristics_result",Self::Comparator=>"get_comparator_result",
    }}
}
fn logical_kind(ty:&JavaType,env:&crate::types::TypeEnv,facts:&crate::facts::FactSet)->Option<NativeSpliteratorKind>{
    let JavaType::Named{name,args}=crate::types::without_nullable(ty) else{return None;};
    let kind=NativeSpliteratorKind::for_java_type(ty)?;
    let head=name.split('.').next()?;
    if env.is_type_parameter_name(name) || env.is_type_parameter_name(head)
        || env.local_type_prefix_blocks(head)
        || crate::call_plan::java_type_owner_is_parsed_source(name,env,facts)
        || !crate::native_operation_backend::default_owner(name,facts){return None;}
    if let Some(selected)=env.static_type_alias(name) {
        let selected=JavaType::Named{name:selected.into(),args:args.clone()};
        if NativeSpliteratorKind::for_java_type(&selected)!=Some(kind){return None;}
    }
    Some(kind)
}
fn owner(ty:&JavaType,env:&ShapeEnv,ctx:ExprShapeContext<'_>)->Option<NativeSpliteratorKind>{
    let kind=logical_kind(ty,env.type_env(),ctx.facts()?)?;
    let JavaType::Named{name,..}=crate::types::without_nullable(ty)else{return None;};
    (!ctx.source_symbols().is_some_and(|symbols|symbols.has_source_type(name))).then_some(kind)
}
fn spellings(kind:NativeSpliteratorKind)->Vec<&'static str>{
    let mut owners=vec!["Spliterator","java.util.Spliterator"];
    match kind {
        NativeSpliteratorKind::Object=>{},
        NativeSpliteratorKind::Int=>owners.extend(["Spliterator.OfPrimitive","java.util.Spliterator.OfPrimitive","Spliterator.OfInt","java.util.Spliterator.OfInt"]),
        NativeSpliteratorKind::Long=>owners.extend(["Spliterator.OfPrimitive","java.util.Spliterator.OfPrimitive","Spliterator.OfLong","java.util.Spliterator.OfLong"]),
        NativeSpliteratorKind::Double=>owners.extend(["Spliterator.OfPrimitive","java.util.Spliterator.OfPrimitive","Spliterator.OfDouble","java.util.Spliterator.OfDouble"]),
    }
    owners
}
fn nullable(mut slot:RustSlotShape)->RustSlotShape{
    let nominal=slot.nominal_java_type().clone();
    slot.java_ty=crate::types::nullable_java_type(slot.java_ty.clone());
    slot.retain_nominal_java_type(&nominal);
    slot
}
fn primitive(ty:PrimitiveType)->RustSlotShape { RustSlotShape::for_storage(JavaType::Primitive(ty)) }
fn same_logical_type(a:&JavaType,b:&JavaType)->bool {
    // Only canonical spellings in this finite protocol. Never suffix-match a
    // SOURCE type or discard generic arguments in order to select an overload.
    match (crate::types::without_nullable(a),crate::types::without_nullable(b)) {
        (JavaType::Named{name:a,args:aa},JavaType::Named{name:b,args:ba})=>{
            fn canonical(s:&str)->&str {match s {
                "Spliterator"=>"java.util.Spliterator",
                "Spliterator.OfInt"=>"java.util.Spliterator.OfInt",
                "Spliterator.OfLong"=>"java.util.Spliterator.OfLong",
                "Spliterator.OfDouble"=>"java.util.Spliterator.OfDouble",
                "IntConsumer"=>"java.util.function.IntConsumer",
                "LongConsumer"=>"java.util.function.LongConsumer",
                "DoubleConsumer"=>"java.util.function.DoubleConsumer",
                "Consumer"=>"java.util.function.Consumer",
                "Comparator"=>"java.util.Comparator",_=>s,
            }}
            canonical(a)==canonical(b)&&aa.len()==ba.len()&&aa.iter().zip(ba).all(|(a,b)|same_logical_type(a,b))
        },
        (a,b)=>a==b,
    }
}
fn same_return_type(actual:&JavaType,expected:&JavaType)->bool {
    if matches!(expected,JavaType::Void|JavaType::Primitive(_)){actual==expected}
    else{same_logical_type(actual,expected)}
}

/// Positive finite native definition, not a SOURCE SelectedInvocation.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct NativeModelReceipt { facet:NativeSpliteratorKind,operation:Operation }
impl NativeModelReceipt {
    pub(crate) fn facet(self)->NativeSpliteratorKind{self.facet}
    pub(crate) fn operation(self)->Operation{self.operation}
}

#[derive(Clone,Debug)]
pub(crate) struct SelectedNativeSpliteratorCall {
    receiver:RustSlotShape,
    argument:Option<RustSlotShape>,
    produced:RustSlotShape,
    model:NativeModelReceipt,
}
impl SelectedNativeSpliteratorCall {
    /// A candidate is a selected default native OWNER, not merely a familiar
    /// method name. Lowering uses this to explicitly refuse an unproved call.
    pub(crate) fn candidate(call:&Expr,receiver:&RustSlotShape,env:&ShapeEnv,ctx:ExprShapeContext<'_>)->bool{
        let Expr::Call{receiver:Some(_),name,args,..}=call else{return false;};
        let Some(operation)=Operation::for_call(name,args.len()) else{return false;};
        let Some(kind)=owner(receiver.nominal_java_type(),env,ctx) else{return false;};
        let Some(facts)=ctx.facts() else{return false;};
        spellings(kind).into_iter().all(|name|
            crate::native_operation_backend::default_owner(name,facts)
                && crate::native_operation_backend::default_member(name,operation.java_name(),args.len(),&[],facts))
    }
    pub(crate) fn select(call:&Expr,receiver:&RustSlotShape,env:&ShapeEnv,ctx:ExprShapeContext<'_>)->Option<Self>{
        Self::checked(call,receiver,env,ctx).ok()
    }
    pub(crate) fn checked(call:&Expr,receiver:&RustSlotShape,env:&ShapeEnv,ctx:ExprShapeContext<'_>)->Result<Self,&'static str>{
        if !Self::candidate(call,receiver,env,ctx){return Err("native Spliterator default owner/member is not selected");}
        let facts=ctx.facts().ok_or("native Spliterator call requires current facts")?;
        let reps=ctx.representations().ok_or("native Spliterator call requires current representations")?;
        if reps.world_plan().is_jvm(){return Err("native Spliterator call cannot use a JVM world");}
        let Expr::Call{origin,receiver:Some(_),name,args,..}=call else{return Err("native Spliterator call requires an instance expression");};
        let operation=Operation::for_call(name,args.len()).ok_or("unsupported native Spliterator operation or arity")?;
        let site=origin.original_site().ok_or("native Spliterator call requires its original invocation site")?;
        if site.original_name()!=operation.java_name(){return Err("native Spliterator operation differs from original invocation");}
        let kind=owner(receiver.nominal_java_type(),env,ctx).ok_or("native Spliterator nominal owner is unproved")?;
        if owner(&receiver.java_ty,env,ctx)!=Some(kind)
            || !receiver.native_allocation.shared() || receiver.native_allocation.interior_mutable()
            || receiver.dispatch!=DispatchShape::Concrete
            || !matches!(receiver.view,ViewShape::Native|ViewShape::SourceSpliteratorWrite(_))
        {return Err("native Spliterator receiver has no selected owning protocol layout");}
        let receiver_is_optional=receiver.optional_element_type().is_some();
        let mut owned=receiver.clone();
        if let Some(payload)=receiver.optional_element_type(){owned=crate::conversion_plan::optional_element_slot_shape(receiver,payload);}
        owned.ownership=OwnershipShape::Owned;owned.borrow_target=BorrowTarget::Carrier;
        let item=match kind {
            NativeSpliteratorKind::Int=>primitive(PrimitiveType::Int),
            NativeSpliteratorKind::Long=>primitive(PrimitiveType::Long),
            NativeSpliteratorKind::Double=>primitive(PrimitiveType::Double),
            NativeSpliteratorKind::Object=>crate::shape_projection::native_collection_stored_child_shape(&owned,0,facts,reps).ok_or("native Spliterator item slot is unproved")?,
        };
        let protocol=native_view_protocol_shapes_for_slot(kind,&item,&owned,facts,reps).ok_or("native Spliterator selected action/comparator schema is unproved")?;
        for (slot,method,arity,prefix) in [
            (&protocol.action,"accept",1,"java.util.function."),
            (&protocol.comparator,"compare",2,"java.util."),
        ] {
            let JavaType::Named{name,..}=crate::types::without_nullable(slot.nominal_java_type()) else {
                return Err("native Spliterator callback protocol has no declared owner");
            };
            let short=name.strip_prefix(prefix).unwrap_or(name);
            let qualified=format!("{prefix}{short}");
            for spelling in [name.as_str(),short,qualified.as_str()] {
                if env.type_env().is_type_parameter_name(spelling)
                    || crate::call_plan::java_type_owner_is_parsed_source(spelling,env.type_env(),facts)
                    || !crate::native_operation_backend::default_owner(spelling,facts)
                    || !crate::native_operation_backend::default_member(spelling,method,arity,&[],facts)
                {return Err("native Spliterator Action/Comparator backend is replaced or shadowed");}
            }
        }

        // Re-render the selected full carrier and compare all three typed ABI
        // arguments. A BoxAny or previous iterator facade cannot enter here.
        let rendered=crate::slot_render::rust_type_for_slot_with_facts_and_representations(&owned,facts,reps);
        let render=|slot:&RustSlotShape|crate::slot_render::rust_type_for_slot_with_facts_and_representations(slot,facts,reps);
        let expected=crate::rust_ir::RustType::Generic{base:crate::java_spliterator_shape::native_view_carrier_name(&owned).ok_or("unsupported native Spliterator domain")?.into(),args:vec![render(&protocol.item),render(&protocol.action),render(&protocol.comparator)]};
        if rendered!=expected{return Err("native Spliterator rendered carrier differs from selected protocol");}
        let action_argument=matches!(operation,Operation::Advance|Operation::Bulk);
        let argument=if action_argument {Some(nullable(protocol.action.clone()))}
            else if operation==Operation::HasCharacteristics {Some(primitive(PrimitiveType::Int))}
            else{None};
        let produced=match operation {
            Operation::Advance|Operation::HasCharacteristics=>primitive(PrimitiveType::Boolean),
            Operation::Bulk=>RustSlotShape::for_storage(JavaType::Void),
            Operation::Estimate|Operation::ExactSize=>primitive(PrimitiveType::Long),
            Operation::Characteristics=>primitive(PrimitiveType::Int),
            Operation::Split=>nullable(owned.clone()),
            Operation::Comparator=>nullable(protocol.comparator),
        };
        let original_units=ctx.source_symbols().and_then(|symbols|symbols.prepared_original_type_replay()).map(|prepared|prepared.units());
        let model=native_model(call,receiver.nominal_java_type(),&protocol.action,produced.nominal_java_type(),env.type_env(),facts,original_units,false)?;
        // The payload layout proof does not consume the receiver null shell.
        let receiver=if receiver_is_optional {nullable(owned)} else {owned};
        Ok(Self{receiver,argument,produced,model})
    }
    pub(crate) fn receiver(&self)->&RustSlotShape{&self.receiver}
    pub(crate) fn argument(&self)->Option<&RustSlotShape>{self.argument.as_ref()}
    pub(crate) fn produced(&self)->&RustSlotShape{&self.produced}
    pub(crate) fn operation(&self)->Operation{self.model.operation()}
    pub(crate) fn native_model(&self)->NativeModelReceipt{self.model}
}

/// The JDK primitive facet has both primitive Action and boxed Consumer
/// overloads. Without a native resolution annotation, only a real typed
/// argument/cast or explicit primitive lambda parameter selects this branch.
fn primitive_action_argument(arg:&Expr,expected:&JavaType,item:PrimitiveType,env:&crate::types::TypeEnv,original_units:Option<&[crate::java_ir::Program]>)->bool {
    if let Expr::Lambda{origin,params,..}=arg {
        if params.len()!=1 || params[0].ty.as_ref()!=Some(&JavaType::Primitive(item)){return false;}
        let Some(site)=origin.original_site()else{return false;};
        let Some(units)=original_units else{return false;};
        let mut matches=0;
        for unit in units {crate::semantic_analysis::walk_program_exprs(unit,&mut |expression|{
            if let Expr::Lambda{origin,params,..}=expression
                && origin.original_site()==Some(site)
                && params.len()==1 && params[0].ty.as_ref()==Some(&JavaType::Primitive(item)){matches+=1;}
        });}
        return matches==1;
    }
    same_logical_type(&crate::types::infer_expr_type(arg,env),expected)
}
fn native_model(
    call:&Expr,receiver_ty:&JavaType,action:&RustSlotShape,result:&JavaType,
    env:&crate::types::TypeEnv,facts:&crate::facts::FactSet,
    original_units:Option<&[crate::java_ir::Program]>,effect_only:bool,
)->Result<NativeModelReceipt,&'static str>{
    let Expr::Call{origin,receiver:Some(_),name,args,resolved,..}=call else{return Err("native model requires an instance call");};
    let operation=Operation::for_call(name,args.len()).ok_or("native model has no such operation/arity")?;
    let kind=logical_kind(receiver_ty,env,facts).ok_or("native model requires a current native receiver definition")?;
    if origin.original_site().is_none_or(|site|site.original_name()!=operation.java_name()){
        return Err("native model requires its original named callsite");
    }
    for spelling in spellings(kind){
        if !crate::native_operation_backend::default_owner(spelling,facts)
            || !crate::native_operation_backend::default_member(spelling,operation.java_name(),args.len(),&[],facts){
            return Err("native model operation backend is replaced");
        }
    }
    if let JavaType::Named{name,..}=crate::types::without_nullable(action.nominal_java_type()) {
        let leaf=name.strip_prefix("java.util.function.").unwrap_or(name);
        for owner in [name.as_str(),leaf] {
            if env.is_type_parameter_name(owner)
                || crate::call_plan::java_type_owner_is_parsed_source(owner,env,facts)
                || !crate::native_operation_backend::default_owner(owner,facts)
                || !crate::native_operation_backend::default_member(owner,"accept",1,&[],facts){return Err("native model Action backend is replaced");}
        }
    }
    for owner in ["Comparator","java.util.Comparator"] {
        if !crate::native_operation_backend::default_owner(owner,facts)
            || !crate::native_operation_backend::default_member(owner,"compare",2,&[],facts){return Err("native model Comparator backend is replaced");}
    }
    if let Some(selected)=resolved {
        // Optional SOURCE invocation metadata is never forged or required for
        // the native definition. Present metadata is counterevidence unless it
        // agrees with this exact finite Java declaration and overload.
        if selected.kind!=CallKind::Instance || !selected.invocation_is_consistent()
            || !selected.type_args.is_empty() || selected.arg_target_types.len()!=args.len()
            || !spellings(kind).contains(&selected.declaring_type.as_str())
        {return Err("resolved invocation contradicts native model owner or arity");}
        if let Some(invocation)=&selected.invocation {
            if invocation.declaration.java_name!=operation.java_name()
                || invocation.declaration.declared_params.len()!=args.len()
                || invocation.declaration.declared_params.iter().any(|param|param.is_varargs)
                || !invocation.declaration.type_params.is_empty(){
                return Err("resolved SOURCE declaration contradicts native model");
            }
        }
        let target=match operation {
            Operation::Advance|Operation::Bulk=>Some(action.nominal_java_type().clone()),
            Operation::HasCharacteristics=>Some(JavaType::Primitive(PrimitiveType::Int)),_=>None,
        };
        if target.as_ref().is_some_and(|target|!same_logical_type(&selected.arg_target_types[0],target)){
            return Err("native Spliterator Consumer bridge overload is not the selected Action protocol");
        }
        if !same_return_type(&selected.return_type,result){return Err("resolved invocation contradicts native model result descriptor");}
        for spelling in spellings(kind){
            if !crate::native_operation_backend::default_member(spelling,operation.java_name(),args.len(),&selected.arg_target_types,facts){
                return Err("resolved native model backend is replaced");
            }
        }
    }else{
        match operation {
            Operation::Advance|Operation::Bulk=>{
                let scalar=match kind {NativeSpliteratorKind::Int=>Some(PrimitiveType::Int),NativeSpliteratorKind::Long=>Some(PrimitiveType::Long),NativeSpliteratorKind::Double=>Some(PrimitiveType::Double),_=>None};
                if !effect_only && scalar.is_some_and(|scalar|!primitive_action_argument(&args[0],action.nominal_java_type(),scalar,env,original_units)){
                    return Err("native primitive Action overload requires an original typed argument or explicit primitive lambda");
                }
                // Object Spliterator has one Consumer operation. Its actual
                // application still goes through checked SAM/Item transport.
            },
            Operation::HasCharacteristics=>{
                if !matches!(crate::types::infer_expr_type(&args[0],env),JavaType::Primitive(PrimitiveType::Byte|PrimitiveType::Short|PrimitiveType::Char|PrimitiveType::Int)){
                    return Err("native model characteristics argument is not an int-compatible primitive");
                }
            },_=>{},
        }
    }
    Ok(NativeModelReceipt{facet:kind,operation})
}

/// Effect/logical-operation model only. No allocation, SOURCE executable body
/// or Item/WRITE authority is granted; those are checked by the caller's own
/// lineage proof and, for actual calls, `checked` with the full physical view.
fn selected_default_contract(
    call:&Expr,receiver_ty:&JavaType,env:&crate::types::TypeEnv,facts:&crate::facts::FactSet,
)->Option<(Operation,JavaType)>{
    let Expr::Call{receiver:Some(_),name,args,..}=call else{return None;};
    let operation=Operation::for_call(name,args.len())?;
    let kind=logical_kind(receiver_ty,env,facts)?;
    let JavaType::Named{args:items,..}=crate::types::without_nullable(receiver_ty)else{return None;};
    let action=match kind {
        NativeSpliteratorKind::Object=>JavaType::Named{name:"java.util.function.Consumer".into(),args:vec![JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(Box::new(items.first()?.clone()))))]},
        NativeSpliteratorKind::Int=>JavaType::Named{name:"java.util.function.IntConsumer".into(),args:vec![]},
        NativeSpliteratorKind::Long=>JavaType::Named{name:"java.util.function.LongConsumer".into(),args:vec![]},
        NativeSpliteratorKind::Double=>JavaType::Named{name:"java.util.function.DoubleConsumer".into(),args:vec![]},
    };
    let comparator_item=match kind {
        NativeSpliteratorKind::Object=>items.first()?.clone(),
        NativeSpliteratorKind::Int=>JavaType::Named{name:"java.lang.Integer".into(),args:vec![]},
        NativeSpliteratorKind::Long=>JavaType::Named{name:"java.lang.Long".into(),args:vec![]},
        NativeSpliteratorKind::Double=>JavaType::Named{name:"java.lang.Double".into(),args:vec![]},
    };
    let result=match operation {
        Operation::Advance|Operation::HasCharacteristics=>JavaType::Primitive(PrimitiveType::Boolean),
        Operation::Bulk=>JavaType::Void,
        Operation::Estimate|Operation::ExactSize=>JavaType::Primitive(PrimitiveType::Long),
        Operation::Characteristics=>JavaType::Primitive(PrimitiveType::Int),
        Operation::Split=>crate::types::without_nullable(receiver_ty).clone(),
        Operation::Comparator=>JavaType::Named{name:"java.util.Comparator".into(),args:vec![JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(Box::new(comparator_item))))]},
    };
    native_model(call,receiver_ty,&RustSlotShape::for_storage(action),&result,env,facts,None,true).ok().map(|model|(model.operation(),result))
}

pub(crate) fn selected_default_operation(
    call:&Expr,receiver_ty:&JavaType,env:&crate::types::TypeEnv,facts:&crate::facts::FactSet,
)->Option<Operation>{selected_default_contract(call,receiver_ty,env,facts).map(|(operation,_)|operation)}

/// Java logical return only; no physical/nullability/allocation permission.
/// Native source/synthetic calls need not carry SOURCE SelectedInvocation.
pub(crate) fn selected_default_return_type(
    call:&Expr,receiver_ty:&JavaType,env:&crate::types::TypeEnv,facts:&crate::facts::FactSet,
)->Option<JavaType>{selected_default_contract(call,receiver_ty,env,facts).map(|(_,result)|result)}
