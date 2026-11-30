use super::*;

#[test]
fn nullable_ingress_item_feedback_requires_current_source_lineage_and_default_backend() {
    let source = format!("{}\n{}", include_str!("../tests/fixtures/KnownManagedFactoryProbe.java"), r#"
class IngressProbe {
 static Spliterator<FactoryItem> relay(Spliterator<FactoryItem> value) { return value; }
 static Spliterator<FactoryItem> born() { return new FactoryCursor(0,1,null); }
 static Spliterator<FactoryItem> inspect() {
  FactoryItem retained=new FactoryCell(7); retained.value();
  Spliterator<FactoryItem> first=born();
  Spliterator<FactoryItem> alias=first;
  return relay(alias);
 }
}
"#);
    let (_,_,facts,reps,plan,_)=crate::lower::publication_test_context(
        vec![("KnownManagedFactoryProbe.java",&source)],"IngressProbe","inspect");
    let selected=nullable_source_spliterator_ingress_items(plan,facts,reps);
    assert!(!selected.is_empty(),"genuine original SOURCE nullable-Item births must exercise feedback");
    for slot in &selected {
        let crate::plan_contracts::SlotResolution::Resolved(root)=plan.native_contract_shape(&slot.node)
            else {panic!("selected original storage must exist: {slot:?}");};
        let mut shape=root.clone();
        for index in &slot.path {
            shape=crate::shape_projection::native_collection_stored_child_shape(&shape,*index,facts,reps).unwrap();
        }
        let item=crate::shape_projection::native_collection_stored_child_shape(&shape,0,facts,reps).unwrap();
        assert!(crate::types::nullable_element_type(&item.java_ty).is_some(),"{slot:?}: {item:?}");
        assert!(!matches!(shape.view,ViewShape::SourceSpliteratorWrite(_)),"public ingress remains READ");
    }
    let mut missing=plan.clone();missing.native_contracts.source_spliterator_view_origins.clear();
    assert!(nullable_source_spliterator_ingress_items(&missing,facts,reps).is_empty(),"native spelling/Item alone is no original producer proof");
    let mut stale=plan.clone();
    for origin in &mut stale.native_contracts.source_spliterator_view_origins {
        std::sync::Arc::make_mut(&mut origin.provider).modifiers.push(crate::java_ir::Modifier::Final);
    }
    assert!(nullable_source_spliterator_ingress_items(&stale,facts,reps).is_empty(),"changed provider cannot donate original Item requirements");
    let mut ambiguous=plan.clone();
    ambiguous.native_contracts.source_spliterator_plans.extend(plan.native_contracts.source_spliterator_plans.clone());
    assert!(nullable_source_spliterator_ingress_items(&ambiguous,facts,reps).is_empty(),"no arbitrary provider row may win a conflicting inventory");
    let mut nonnullable=plan.clone();
    for provider in &mut nonnullable.native_contracts.source_spliterator_plans {
        if let Some(item)=&mut provider.native_item_slot {
            item.java_ty=crate::types::without_nullable(&item.java_ty).clone();
        }
    }
    assert!(nullable_source_spliterator_ingress_items(&nonnullable,facts,reps).is_empty(),"nonnull producer metadata must not invent a null shell");
    for provenance in [crate::facts::FactProvenance::UserOverride,crate::facts::FactProvenance::ExternalLibraryPack] {
        let mut replaced=facts.clone();
        replaced.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name:"java.util.Spliterator".into(),rust_type_name:"Spliterator".into(),reference_identity_method:None,provenance,
        });
        assert!(nullable_source_spliterator_ingress_items(plan,&replaced,reps).is_empty(),"same Rust spelling is still a replaced native backend: {provenance:?}");
    }

    // A real direct-root birth uses the same global allocation mechanism as
    // inherited providers, but its complete own-body lease is independent.
    let direct=r#"
import java.util.Spliterator;
import java.util.function.Consumer;
interface Item { int value(); }
class Cell implements Item { public int value(){return 7;} }
class Cursor implements Spliterator<Item> {
 Item item; int remaining;
 Cursor(Item item){this.item=item;remaining=1;}
 public boolean tryAdvance(Consumer<? super Item> action){java.util.Objects.requireNonNull(action);if(remaining==0)return false;remaining=0;action.accept(item);return true;}
 public void forEachRemaining(Consumer<? super Item> action){java.util.Objects.requireNonNull(action);while(remaining>0){remaining=0;action.accept(item);}}
 public Spliterator<Item> trySplit(){return null;}
 public long estimateSize(){return remaining;}
 public int characteristics(){return Spliterator.SIZED;}
}
class Probe {static long run(){Item live=new Cell();live.value();Spliterator<Item> value=new Cursor(null);return value.estimateSize();}}
"#;
    let (program,summaries,facts,_,plan,emission)=crate::lower::publication_test_context(
        vec![("Probe.java",direct)],"Probe","run");
    let inventory=&plan.native_contracts;
    let provider=inventory.source_spliterator_plans.iter().find(|provider|provider.owner=="Cursor").unwrap();
    assert!(provider.flattened_state_base.is_none(),"direct-root proof must not forge inherited construction");
    assert!(direct_source_spliterator_retention_has_body_context(provider,inventory,program,summaries,emission,facts));
    assert!(facts.storage_placement_for("Cursor").shared(),"actual native boundary retains the original SOURCE payload header");
    let mut missing=inventory.clone();missing.source_spliterator_view_origins.clear();
    assert!(!direct_source_spliterator_retention_has_body_context(provider,&missing,program,summaries,emission,facts),"no original birth lineage grants no allocation demand");
    assert!(!direct_source_spliterator_retention_has_body_context(provider,inventory,program,program,emission,facts),"declaration-only body context is not complete");
    assert!(!direct_source_spliterator_retention_has_body_context(provider,inventory,program,summaries,crate::source_emission::SourceEmissionPlan::empty(),facts),"non-emitted SOURCE body grants no allocation");
    let mut replaced=facts.clone();
    replaced.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{
        type_name:"java.util.Spliterator".into(),rust_type_name:"Spliterator".into(),reference_identity_method:None,provenance:crate::facts::FactProvenance::UserOverride,
    });
    assert!(!direct_source_spliterator_retention_has_body_context(provider,inventory,program,summaries,emission,&replaced));
}
