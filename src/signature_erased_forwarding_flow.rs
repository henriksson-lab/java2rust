//! A selected canonical return may refine an Object local's value ABI.
//! Demand alone never proves an opaque competing producer canonical.
use super::*;
pub(super) fn publish(constraints:&SignatureConstraintState,usage:&UsageFacts,facts:&FactSet,reps:&RepresentationPlan,plan:&mut SignaturePlan){
    fn value(plan:&SignaturePlan,node:&SignatureDependencyNode,path:&[usize],facts:&FactSet,reps:&RepresentationPlan)->Option<RustSlotShape>{
        let crate::plan_contracts::SlotResolution::Resolved(shape)=plan.native_contract_shape(node)else{return None};
        let mut shape=shape.clone();for index in path{shape=crate::shape_projection::native_collection_stored_child_shape(&shape,*index,facts,reps)?;}
        crate::erased_reference_storage::canonical_header_slot(&shape,facts).then_some(shape)
    }
    let effective=EffectiveFacts::new(facts);
    if ["Object","java.lang.Object"].iter().any(|owner|crate::native_jdk_string::replacement_backend_selected(owner,&effective)){return;}
    let edges=collection_storage_edges(constraints,usage,CollectionStorageEdgeKind::All);
    publish_supplier_endpoints(constraints,&edges,facts,reps,plan);
    let mut targets=HashMap::<SignatureDependencyNode,Vec<(SignatureDependencyNode,Vec<usize>)>>::new();
    for(source,target,_,kind)in &edges{
        if !matches!(kind,CollectionStorageProjection::Value|CollectionStorageProjection::Alias)
            ||!target.1.is_empty()||source.0==target.0&&source.1==target.1
            ||!matches!(&target.0,SignatureDependencyNode::MethodLocal{..}|SignatureDependencyNode::ConstructorLocal{..}){continue;}
        if let SignatureDependencyNode::MethodLocal{method,..}=&target.0{
            if !plan.rust_method_names_by_java_key.iter().any(|(key,name)|key.owner()==method.type_name()&&name==&method.rust_name){continue;}
        }
        let crate::plan_contracts::SlotResolution::Resolved(shape)=plan.native_contract_shape(&target.0)else{continue};
        if !matches!(crate::types::without_nullable(shape.nominal_java_type()),JavaType::Named{name,args}
            if args.is_empty()&&matches!(name.as_str(),"Object"|"java.lang.Object"))
            ||!effective.native_erased_object_carrier(shape.nominal_java_type()){continue;}
        targets.entry(target.0.clone()).or_default().push((source.0.clone(),source.1.clone()));
    }
    loop{
        let mut updates=Vec::new();
        for(target,inputs)in &targets{
            let crate::plan_contracts::SlotResolution::Resolved(before)=plan.native_contract_shape(target)else{continue};
            if crate::erased_reference_storage::canonical_header_slot(before,facts){continue;}
            let Some(values)=inputs.iter().map(|(node,path)|value(plan,node,path,facts,reps)).collect::<Option<Vec<_>>>()else{continue};
            if values.is_empty()||before.native_allocation.sync()&&values.iter().any(|v|!v.native_allocation.sync()){continue;}
            let nominal=before.nominal_java_type().clone();let mut shape=before.clone();
            let object=crate::types::without_nullable(&nominal).clone();
            shape.java_ty=if before.optional_element_type().is_some()||values.iter().any(|v|v.optional_element_type().is_some()){
                crate::types::nullable_java_type(object)
            }else{object};
            shape.ownership=OwnershipShape::Owned;shape.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
            shape.view=ViewShape::Native;shape.dispatch=DispatchShape::Concrete;shape.erased_reference_storage.require_canonical_at(&[]);
            shape.retain_nominal_java_type(&nominal);updates.push((target.clone(),shape));
        }
        if updates.is_empty(){break;}
        for(node,shape)in updates{
            match node{
                SignatureDependencyNode::MethodLocal{method,name,binding}=>{
                    let java_keys=plan.rust_method_names_by_java_key.iter().filter(|(key,rust_name)|
                        key.owner()==method.type_name()&&rust_name.as_str()==method.rust_name)
                        .map(|(key,_)|key.clone()).collect::<Vec<_>>();
                    if java_keys.is_empty(){continue;}
                    let Some(sig)=plan.methods.get_mut(&method)else{continue};
                    let matches=sig.locals.iter().enumerate().filter(|(_,l)|binding.as_ref().map_or_else(||l.name()==name,|b|l.binding()==b)).map(|(i,_)|i).collect::<Vec<_>>();
                    let[index]=matches.as_slice()else{continue};sig.locals[*index].shape=shape.clone();sig.locals[*index].proven_non_null=shape.optional_element_type().is_none();
                    let updated=sig.clone();for key in java_keys{
                        if let Some(rows)=plan.methods_by_java_key.by_owner.get_mut(key.owner()){
                            if rows.contains_key(&key){rows.insert(key,updated.clone());}
                        }
                    }
                },
                SignatureDependencyNode::ConstructorLocal{constructor,name,binding}=>{
                    let Some(sig)=plan.constructors.get_mut(&constructor)else{continue};
                    let matches=sig.locals.iter().enumerate().filter(|(_,l)|binding.as_ref().map_or_else(||l.name()==name,|b|l.binding()==b)).map(|(i,_)|i).collect::<Vec<_>>();
                    let[index]=matches.as_slice()else{continue};sig.locals[*index].shape=shape.clone();sig.locals[*index].proven_non_null=shape.optional_element_type().is_none();
                },_=>{},
            }
        }
    }
}

// The selected generic callee may require a canonical Supplier result. Its
// caller's aliases must use the same lazy callback ABI, not merely carry a
// canonical path marker beside a still-concrete Rust generic argument.
fn publish_supplier_endpoints(constraints:&SignatureConstraintState,edges:&[NativeCollectionStorageEdge],facts:&FactSet,reps:&RepresentationPlan,plan:&mut SignaturePlan){
    fn supported(shape:&RustSlotShape,node:&SignatureDependencyNode,state:&SignatureConstraintState,facts:&FactSet)->bool {
        let Some(original)=state.method_allocation_slots.get(node)else{return false};
        method_generic_projection::native_supplier_role(&original.ty,&original.scope,facts)
            &&method_generic_projection::native_supplier_role(shape.nominal_java_type(),&original.scope,facts)
    }
    fn install(node:&SignatureDependencyNode,shape:RustSlotShape,plan:&mut SignaturePlan)->bool {
        let method=match node{
            SignatureDependencyNode::MethodParam{method,..}|SignatureDependencyNode::MethodReturn{method}
            |SignatureDependencyNode::MethodLocal{method,..}=>method,
            _=>return false,
        };
        let Some(signature)=plan.methods.get_mut(method)else{return false};
        match node {
            SignatureDependencyNode::MethodParam{index,..}=>{let Some(p)=signature.params.get_mut(*index)else{return false};p.shape=shape;},
            SignatureDependencyNode::MethodReturn{..}=>signature.return_shape=Some(shape),
            SignatureDependencyNode::MethodLocal{name,binding,..}=>{
                let rows=signature.locals.iter().enumerate().filter(|(_,l)|binding.as_ref().map_or_else(||l.name()==name,|id|l.binding()==id)).map(|(i,_)|i).collect::<Vec<_>>();
                let [index]=rows.as_slice()else{return false};signature.locals[*index].shape=shape;
            },_=>return false,
        }
        let updated=signature.clone();let keys=plan.rust_method_names_by_java_key.iter().filter(|(key,rust)|key.owner()==method.type_name()&&rust.as_str()==method.rust_name).map(|(key,_)|key.clone()).collect::<Vec<_>>();
        for key in keys{if let Some(rows)=plan.methods_by_java_key.by_owner.get_mut(key.owner()){if rows.contains_key(&key){rows.insert(key,updated.clone());}}}
        true
    }
    loop {
        let mut pending=Vec::new();
        for(source,target,_,kind)in edges{
            if !matches!(kind,CollectionStorageProjection::Value|CollectionStorageProjection::Alias)
                ||!source.1.is_empty()||!target.1.is_empty()||source.0==target.0{continue;}
            for(destination,authority)in [(source,target),(target,source)]{
                let (crate::plan_contracts::SlotResolution::Resolved(before),crate::plan_contracts::SlotResolution::Resolved(required))=
                    (plan.native_contract_shape(&destination.0),plan.native_contract_shape(&authority.0))else{continue};
                if !supported(before,&destination.0,constraints,facts)||!supported(required,&authority.0,constraints,facts){continue;}
                if before.erased_reference_storage.at(&[0])==crate::erased_reference_storage::ErasedReferenceLayout::CanonicalHeader
                    ||required.erased_reference_storage.at(&[0])!=crate::erased_reference_storage::ErasedReferenceLayout::CanonicalHeader{continue;}
                let Some(child)=crate::shape_projection::native_collection_stored_child_shape(before,0,facts,reps)else{continue};
                let Some(required_child)=crate::shape_projection::native_collection_stored_child_shape(required,0,facts,reps)else{continue};
                // The callback remains in its original Local/Sync domain. A
                // physical result ABI request never upgrades captured state.
                if !child.native_allocation.sync()&&required_child.native_allocation.sync(){continue;}
                let object=JavaType::Named{name:"java.lang.Object".into(),args:vec![]};
                let object=if child.optional_element_type().is_some()||required_child.optional_element_type().is_some(){crate::types::nullable_java_type(object)}else{object};
                let JavaType::Named{name,..}=crate::types::without_nullable(&before.java_ty)else{continue};
                let mut shape=before.clone();let supplier=JavaType::Named{name:name.clone(),args:vec![object]};
                shape.java_ty=if before.optional_element_type().is_some(){crate::types::nullable_java_type(supplier)}else{supplier};
                // These paths describe the newly selected erased RESULT
                // header, not the original typed SOURCE payload retained by
                // its existing factory. A synchronized payload may live in a
                // local erased header; the reverse domain upgrade is refused.
                shape.nested_native_allocations.retain(|(path,_)|path.first()!=Some(&0));
                for(path,placement)in &required.nested_native_allocations{if path.first()==Some(&0){shape.nested_native_allocations.push((path.clone(),*placement));}}
                shape.erased_reference_storage.require_canonical_at(&[0]);shape.retain_nominal_java_type(before.nominal_java_type());
                pending.push((destination.0.clone(),shape));
            }
        }
        let mut changed=false;for(node,mut shape)in pending{
            if let crate::plan_contracts::SlotResolution::Resolved(current)=plan.native_contract_shape(&node)
                &&let Some(child)=crate::shape_projection::native_collection_stored_child_shape(current,0,facts,reps)
                &&child.optional_element_type().is_some()
                &&let JavaType::Named{args,..}=match &mut shape.java_ty{JavaType::Nullable(inner)=>inner.as_mut(),ty=>ty}
                &&let Some(child)=args.first_mut(){*child=crate::types::nullable_java_type(child.clone());}
            changed|=install(&node,shape,plan);
        }if !changed{break;}
    }
}
