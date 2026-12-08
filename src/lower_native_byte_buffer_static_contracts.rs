use super::super::native_path_original_contracts::{
    prepared_batch_method, prepared_original_batch,
};
use super::*;
use crate::native_byte_buffer_factory::OWNER;

const CANDIDATES: &str = r#"class FactoryCandidates {
 static java.nio.CharBuffer characters(){return java.nio.CharBuffer.allocate(1);}
 static int foreign(){return SourceFactory.wrap(1);}
 static java.nio.ByteBuffer nativeBuffer(){return java.nio.ByteBuffer.allocate(3);}
 static java.nio.ByteBuffer inherited(){return java.nio.MappedByteBuffer.allocate(2);}
}
class SourceFactory {static int wrap(int value){return value;}}
"#;

#[test]
fn unrelated_original_factories_do_not_enter_native_scope_proof() {
    let batch = prepared_original_batch(vec![("FactoryCandidates.java", CANDIDATES)]);
    for (method_name, expected) in [("characters", "java.nio.CharBuffer"), ("foreign", "SourceFactory")] {
        let (ctx, env, method) = prepared_batch_method(batch, "FactoryCandidates", method_name);
        let Stmt::Return(Some(expr @ Expr::Call { receiver: Some(receiver), name, args, resolved, origin, .. })) = &method.body.as_ref().unwrap().statements[0] else { panic!("actual original factory"); };
        let raw = ctx.prepared_original_types.unwrap().method_selections().unwrap()
            .selection_for_call_snapshot(origin.original_site().unwrap()).unwrap().unwrap();
        assert_eq!(raw.target_binary_owner(), expected, "{expr:?}");
        take_scope_attempts();
        assert!(plan(Some(receiver), name, args, resolved.as_ref(), &env, ctx).is_none());
        assert_eq!(take_scope_attempts(), 0, "an unrelated original callee must not hash the environment or replay a program");
        crate::native_byte_buffer_factory::take_in_program_scope_attempts();
        assert!(crate::native_byte_buffer_factory::in_program(expr, ctx.current_type.unwrap(), ctx.program, ctx.prepared_original_types.unwrap(), ctx.facts).is_none());
        assert_eq!(crate::native_byte_buffer_factory::take_in_program_scope_attempts(), 0, "usage selection must share the negative gate");
    }
    // The filter checks the selected declaring owner, not the qualifier leaf.
    let (ctx, env, method) = prepared_batch_method(batch, "FactoryCandidates", "inherited");
    let Stmt::Return(Some(Expr::Call { receiver: Some(receiver), name, args, resolved, .. })) = &method.body.as_ref().unwrap().statements[0] else { panic!("inherited static method"); };
    take_scope_attempts();
    assert!(plan(Some(receiver), name, args, resolved.as_ref(), &env, ctx).is_some());
    assert!(take_scope_attempts() > 0);
    crate::native_byte_buffer_factory::take_in_program_scope_attempts();
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else { unreachable!() };
    assert!(crate::native_byte_buffer_factory::in_program(expr, ctx.current_type.unwrap(), ctx.program, ctx.prepared_original_types.unwrap(), ctx.facts).is_some());
    assert!(crate::native_byte_buffer_factory::take_in_program_scope_attempts() > 0);
}

#[test]
fn native_factory_candidates_keep_byte_freshness_with_restored_file_metadata() {
    let batch = prepared_original_batch(vec![("FactoryCandidates.java", CANDIDATES)]);
    let (ctx, env, method) = prepared_batch_method(batch, "FactoryCandidates", "native_buffer");
    let Stmt::Return(Some(Expr::Call { receiver: Some(receiver), name, args, resolved, origin, .. })) = &method.body.as_ref().unwrap().statements[0] else { panic!("native factory"); };
    let raw = ctx.prepared_original_types.unwrap().method_selections().unwrap()
        .selection_for_call_snapshot(origin.original_site().unwrap()).unwrap().unwrap();
    let path = raw.path().to_path_buf();
    let original = std::fs::read(&path).unwrap();
    let metadata = std::fs::metadata(&path).unwrap();
    let times = std::fs::FileTimes::new().set_modified(metadata.modified().unwrap()).set_accessed(metadata.accessed().unwrap());
    struct Restore { path: std::path::PathBuf, bytes: Vec<u8>, times: std::fs::FileTimes }
    impl Drop for Restore { fn drop(&mut self) {
        std::fs::write(&self.path, &self.bytes).unwrap();
        std::fs::File::options().write(true).open(&self.path).unwrap().set_times(self.times).unwrap();
    }}
    take_scope_attempts();
    assert!(plan(Some(receiver), name, args, resolved.as_ref(), &env, ctx).is_some());
    assert!(take_scope_attempts() > 0);
    let mut changed = original.clone();
    let at = CANDIDATES.find("allocate(3)").unwrap() + "allocate(".len();
    changed[at] = b'4';
    assert_eq!(changed.len(), original.len());
    let restore = Restore { path: path.clone(), bytes: original, times };
    std::fs::write(&path, changed).unwrap();
    std::fs::File::options().write(true).open(&path).unwrap().set_times(times).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), metadata.modified().unwrap());
    take_scope_attempts();
    let stale = plan(Some(receiver), name, args, resolved.as_ref(), &env, ctx).is_some();
    let attempts = take_scope_attempts();
    drop(restore);
    assert!(!stale, "same-size/restored-mtime source edits still invalidate native planning");
    assert!(attempts > 0, "genuine native candidates must retain the full environment check");
    assert!(plan(Some(receiver), name, args, resolved.as_ref(), &env, ctx).is_some());
}

fn assert_native_factories(ctx: LowerCtx<'_>, env: &ShapeEnv, method: &MethodDecl) -> usize {
    let mut count = 0;
    crate::semantic_analysis::walk_block_exprs(method.body.as_ref().unwrap(), &mut |expr| {
        let Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            resolved,
            ..
        } = expr
        else {
            return;
        };
        if !matches!(
            name.as_str(),
            "allocate" | "allocateDirect" | "allocate_direct" | "wrap"
        ) {
            return;
        }
        let written = match &**receiver {
            Expr::Var(name, _) => Some(name.clone()),
            _ => crate::stdlib::qualified_static_owner_java_name(receiver),
        };
        let Some(written) = written else {
            return;
        };
        if !matches!(written.as_str(), "java.nio.ByteBuffer" | "ByteBuffer") {
            return;
        }
        let prepared = ctx.prepared_original_types.unwrap();
        assert!(crate::native_byte_buffer_factory::in_program(
            expr, ctx.current_type.unwrap(), ctx.program, prepared, ctx.facts,
        ).is_some());
        let detached = expr.clone();
        assert!(crate::native_byte_buffer_factory::in_program(
            &detached, ctx.current_type.unwrap(), ctx.program, prepared, ctx.facts,
        ).is_none(), "a copied original site cannot acquire an actual current-expression receipt");
        let mut edited = expr.clone();
        let Expr::Call { args: edited_args, .. } = &mut edited else { unreachable!() };
        edited_args[0] = Expr::Literal(Literal::Null);
        assert!(crate::native_byte_buffer_factory::in_program(
            &edited, ctx.current_type.unwrap(), ctx.program, prepared, ctx.facts,
        ).is_none());
        let target = plan(Some(receiver), name, args, resolved.as_ref(), env, ctx)
            .unwrap_or_else(|| panic!("actual native factory lost original selection: {expr:?}"));
        let CallTargetPlan::ExternalFacadeReceiver {
            rust_path,
            receiver_abi,
            receiver_type,
            ..
        } = target
        else {
            panic!("canonical associated recipe")
        };
        assert!(rust_path.starts_with("JavaNioByteBuffer::"), "{rust_path}");
        assert_eq!(receiver_abi, ReceiverAbi::AssociatedFunction);
        assert_eq!(receiver_type, OWNER);
        assert!(
            matches!(plan_call_expr_with_lower_context(Some(receiver),name,args,resolved.as_ref(),ctx,env),
            CallExprPlan::Target(CallTargetPlan::ExternalFacadeReceiver{ref rust_path,..}) if rust_path.starts_with("JavaNioByteBuffer::"))
        );
        count += 1;
    });
    count
}

fn named_wrap<'a>(program: &'a Program, name: &str) -> (&'a TypeDecl, &'a Expr) {
    let owner=program.types.iter().find(|owner|owner.name==name).unwrap();
    let method=owner.members.iter().find_map(|member|match member {
        Member::Method(method) if method.name=="bytes"=>Some(method),_=>None,
    }).unwrap();
    let call=method.body.as_ref().unwrap().statements.iter().find_map(|statement|match statement {
        Stmt::VarDecl {initializer:Some(call @ Expr::Call {name,..}),..} if name=="wrap"=>Some(call),_=>None,
    }).unwrap();
    (owner,call)
}

#[test]
fn actual_buffer_scalar_batch_preserves_native_factories_and_source_local_signature() {
    let source = include_str!("../tests/fixtures/native_buffer_scalar/BufferScalarProbe.java");
    let batch = prepared_original_batch(vec![("BufferScalarProbe.java", source)]);
    let (ctx, env, method) = prepared_batch_method(batch, "BufferScalarProbe", "bytes");
    let factories = assert_native_factories(ctx, &env, method);
    let prepared=ctx.prepared_original_types.unwrap();
    let support=ctx.support_local_type_program;
    let (support_owner,support_call)=named_wrap(support,ctx.current_type.unwrap());
    assert!(prepared.constructor_body_scope(support).unwrap().is_none(),
        "capture append still grants no constructor/body replay scope");
    assert!(prepared.capture_preserved_named_method_selection(support,support_owner,support_call).unwrap().is_some());
    assert!(crate::native_byte_buffer_factory::in_program(
        support_call,&support_owner.name,support,prepared,ctx.facts,
    ).is_some(), "storage analysis consumes the actual pre-signature capture program");
    let detached_call=support_call.clone();
    assert!(prepared.capture_preserved_named_method_selection(support,support_owner,&detached_call).unwrap().is_none());
    assert!(prepared.capture_preserved_named_method_selection(support,&support_owner.clone(),support_call).unwrap().is_none());
    let projection=crate::original_java_authority::current_capture_declaration_projection(support).unwrap();
    let copied=support.types.iter().find(|owner|owner.source_names.is_none()).unwrap();
    let lexical=projection.logical_owner(copied).unwrap();
    for owner in [copied,lexical] {
        assert!(prepared.capture_preserved_named_method_selection(support,owner,support_call).unwrap().is_none(),
            "capture/local declarations receive no named METHOD continuation");
    }
    let reject=|changed:Program| {
        let (owner,call)=named_wrap(&changed,&support_owner.name);
        assert!(!matches!(prepared.capture_preserved_named_method_selection(&changed,owner,call),Ok(Some(_))));
    };
    let mut changed=support.clone();
    let owner=changed.types.iter_mut().find(|owner|owner.name==support_owner.name).unwrap();
    let Member::Method(changed_method)=owner.members.iter_mut().find(|member|matches!(member,Member::Method(method) if method.name=="bytes")).unwrap()else{unreachable!()};
    changed_method.body.as_mut().unwrap().statements.push(Stmt::Return(Some(Expr::Literal(Literal::Int(0)))));
    reject(changed);
    let mut removed=support.clone();removed.types.retain(|owner|owner.source_names.is_some());reject(removed);
    let mut duplicate=support.clone();duplicate.types.push(copied.clone());reject(duplicate);
    let mut added=support.clone();added.types.push(support_owner.clone());reject(added);
    let other_batch=prepared_original_batch(vec![("BufferScalarProbe.java",source)]);
    let (other,_,_)=prepared_batch_method(other_batch,"BufferScalarProbe","bytes");
    let other_prepared=other.prepared_original_types.unwrap();
    let (other_owner,other_call)=named_wrap(other.support_local_type_program,other.current_type.unwrap());
    assert_eq!(other_owner.original_declaration,support_owner.original_declaration,
        "same source IDs do not identify the owned execution");
    assert!(other_prepared.capture_preserved_named_method_selection(support,support_owner,support_call).unwrap().is_none());
    let selected=other_prepared.capture_preserved_named_method_selection(other.support_local_type_program,other_owner,other_call).unwrap().unwrap();
    let path=selected.original_selection().path().to_path_buf();
    let original=std::fs::read(&path).unwrap();let mut stale=original.clone();stale.push(b'\n');
    std::fs::write(&path,stale).unwrap();
    let result=other_prepared.capture_preserved_named_method_selection(other.support_local_type_program,other_owner,other_call);
    std::fs::write(&path,original).unwrap();
    assert!(!matches!(result,Ok(Some(_))), "stale source environment cannot retain METHOD authority");
    let mut backings = ctx.current_local_shapes.iter().filter(|local| local.name() == "backing");
    let backing = backings.next().expect("actual solved input array").shape();
    assert!(backings.next().is_none(), "the fixture has one exact backing binding");
    assert!(backing.native_allocation.shared() && backing.native_allocation.interior_mutable()
        && backing.native_allocation.sync(), "wrap retains the original synchronized array: {backing:?}");
    let (evaluation_ctx, evaluation_env, evaluation) =
        prepared_batch_method(batch, "BufferScalarProbe", "evaluation");
    assert_eq!(
        factories + assert_native_factories(evaluation_ctx, &evaluation_env, evaluation),
        4,
        "wrap/offsetwrap/allocate/allocateDirect actual paths"
    );
    // Production lower_method performs wildcard input reification before
    // lowering the body. Exercise that complete entry, not only direct plans
    // against expressions borrowed from an artificial method context.
    let emitted = [(ctx, method), (evaluation_ctx, evaluation)].map(|(ctx, method)| {
        let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type.unwrap()).unwrap();
        let effective = crate::inherited_members::method_with_synthesized_source_wildcard_params_cow(
            method, owner, &[ctx.program, ctx.support_local_type_program, ctx.source_summary_type_program],
        );
        assert!(matches!(effective, std::borrow::Cow::Borrowed(_)));
        assert!(std::ptr::eq(effective.as_ref(), method));
        let function = super::super::lower_method(ctx.program, owner, method, ctx);
        let text = emit::emit_file(&RustFile { items: vec![RustItem::Function(function)] });
        assert!(!text.contains("unresolved Java static call"), "{text}");
        text
    });
    for path in ["wrap_range", "wrap", "allocate_direct"] {
        assert_eq!(emitted[0].matches(&format!("JavaNioByteBuffer::{path}(")).count(), 1,
            "actual bytes method: {}", emitted[0]);
    }
    assert_eq!(emitted[1].matches("JavaNioByteBuffer::allocate(").count(), 1,
        "actual evaluation method: {}", emitted[1]);
    let comparison=emitted[0].lines().find(|line|line.contains("get_at(")
        && line.contains("let __java_right: i32 = 1i32.wrapping_neg()"))
        .expect("actual indexed byte comparison against the negative int constant");
    assert!(comparison.contains("get_at(__java_call_argument_0) }? as i32"),
        "checked byte must complete once before Java int promotion: {comparison}");
    let backing_birth = emitted[0].lines().find(|line|line.contains("let backing:")).unwrap();
    assert!(backing_birth.contains("std::sync::Arc::new(std::sync::Mutex::new("),
        "the original allocation must have its required domain from birth: {backing_birth}");
    assert!(!backing_birth.contains("std::rc::Rc::new("), "{backing_birth}");
    let (ctx, _, method) = prepared_batch_method(batch, "BufferScalarProbe", "source_lookalikes");
    let Stmt::LocalType(local) = &method.body.as_ref().unwrap().statements[0] else {
        panic!("actual local SOURCE")
    };
    assert_eq!(
        local.name,
        local
            .original_declaration
            .as_ref()
            .unwrap()
            .local_wire_name()
    );
    assert!(
        ctx.facts.type_capability_overrides.iter().any(
            |row| row.type_name == local.name && row.provenance == FactProvenance::ParsedSource
        )
    );
    let put = local
        .members
        .iter()
        .find_map(|m| match m {
            Member::Method(m) if m.name == "put" => Some(m),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        put.return_type,
        JavaType::Named {
            name: local.name.clone(),
            args: vec![]
        }
    );
    let signature = ctx.signatures.required_method_signature(local, put);
    let shape = signature.return_shape().expect("actual local return slot");
    let rendered = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        shape,
        ctx.facts,
        ctx.representations,
    ));
    assert!(
        !rendered.contains("JavaNioByteBuffer"),
        "local SOURCE ABI: {rendered}"
    );
}

#[test]
fn imported_native_factory_outside_local_shadow_keeps_exact_owner_and_frame() {
    let source = r#"import java.nio.ByteBuffer;
class P {
 static ByteBuffer before(){return ByteBuffer.allocate(1);}
 static int local(){class ByteBuffer{} ByteBuffer b=new ByteBuffer();return 0;}
 static ByteBuffer after(){return ByteBuffer.wrap(new byte[2]);}
 static ByteBuffer evaluated(){return receiver().allocate(2);}
 static ByteBuffer receiver(){throw new IllegalStateException();}
 static Foreign.ByteBuffer foreign(){return Foreign.ByteBuffer.allocate(2);}
 static byte narrow(int guard){if(guard<0)throw new Error();return (byte)-1;}
 static boolean narrowNegative(){return narrow(0)!=-1;}
}
class Foreign { static class ByteBuffer {static ByteBuffer allocate(int size){return new ByteBuffer();}} }
"#;
    let batch = prepared_original_batch(vec![("P.java", source)]);
    for method_name in ["before", "after"] {
        let (ctx, env, method) = prepared_batch_method(batch, "P", method_name);
        assert_eq!(assert_native_factories(ctx, &env, method), 1);
        let Stmt::Return(Some(Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            resolved,
            ..
        })) = &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("factory")
        };
        let (_, _, other) = prepared_batch_method(
            batch,
            "P",
            if method_name == "before" {
                "after"
            } else {
                "before"
            },
        );
        assert!(
            plan(
                Some(receiver),
                name,
                args,
                resolved.as_ref(),
                &env,
                LowerCtx {
                    current_method_decl: Some(other),
                    current_method: Some(&other.name),
                    ..ctx
                }
            )
            .is_none()
        );
        let unchanged_frame = method.clone();
        assert!(
            plan(
                Some(receiver),
                name,
                args,
                resolved.as_ref(),
                &env,
                LowerCtx {
                    current_method_decl: Some(&unchanged_frame),
                    ..ctx
                }
            )
            .is_some(),
            "an independently equal complete current frame remains valid"
        );
        let mut edited_frame = method.clone();
        edited_frame
            .body
            .as_mut()
            .unwrap()
            .statements
            .push(Stmt::Return(Some(Expr::Literal(Literal::Null))));
        assert!(
            plan(
                Some(receiver),
                name,
                args,
                resolved.as_ref(),
                &env,
                LowerCtx {
                    current_method_decl: Some(&edited_frame),
                    ..ctx
                }
            )
            .is_none(),
            "same original callable ID cannot authorize an edited body"
        );
        let mut metadata_edit = method.clone();
        let Stmt::Return(Some(Expr::Call {
            receiver: Some(edited_receiver),
            ..
        })) = &mut metadata_edit.body.as_mut().unwrap().statements[0]
        else {
            panic!("factory")
        };
        let Expr::Var(_, origin) = &mut **edited_receiver else {
            panic!("imported TYPE token")
        };
        *origin = Default::default();
        assert_eq!(
            &metadata_edit, method,
            "native value equality deliberately ignores FIELD syntax metadata"
        );
        assert!(
            plan(
                Some(receiver),
                name,
                args,
                resolved.as_ref(),
                &env,
                LowerCtx {
                    current_method_decl: Some(&metadata_edit),
                    ..ctx
                }
            )
            .is_none(),
            "the current frame comparison must retain native FIELD metadata"
        );
        let copied_receiver = (**receiver).clone();
        assert!(
            plan(
                Some(&copied_receiver),
                name,
                args,
                resolved.as_ref(),
                &env,
                ctx
            )
            .is_none()
        );
        let mut facts = ctx.facts.clone();
        facts
            .external_crate_type_mapping_facts
            .push(crate::facts::ExternalCrateTypeMappingFact {
                type_name: OWNER.into(),
                rust_type_name: "JavaNioByteBuffer".into(),
                reference_identity_method: None,
                provenance: FactProvenance::UserOverride,
            });
        let Stmt::Return(Some(original_call)) = &method.body.as_ref().unwrap().statements[0] else { unreachable!() };
        assert!(crate::native_byte_buffer_factory::in_program(
            original_call, ctx.current_type.unwrap(), ctx.program, ctx.prepared_original_types.unwrap(), &facts,
        ).is_none(), "a selected backend replacement owns the allocation contract too");
        assert!(
            plan(
                Some(receiver),
                name,
                args,
                resolved.as_ref(),
                &env,
                LowerCtx {
                    facts: &facts,
                    ..ctx
                }
            )
            .is_none()
        );
    }
    let (ctx, env, method) = prepared_batch_method(batch, "P", "evaluated");
    let Stmt::Return(Some(Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        resolved,
        ..
    })) = &method.body.as_ref().unwrap().statements[0]
    else {
        panic!("evaluated static receiver")
    };
    assert!(
        plan(Some(receiver), name, args, resolved.as_ref(), &env, ctx).is_none(),
        "associated function must not discard receiver effects"
    );
    let (foreign, _, method) = prepared_batch_method(batch, "P", "foreign");
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else { panic!("SOURCE factory"); };
    assert!(crate::native_byte_buffer_factory::in_program(
        expr, foreign.current_type.unwrap(), foreign.program,
        foreign.prepared_original_types.unwrap(), foreign.facts,
    ).is_none(), "an actual SOURCE same-leaf factory cannot select the native allocation ABI");
    let (narrow,_,method)=prepared_batch_method(batch,"P","narrow_negative");
    let owner=find_context_type_decl_by_erased_name(narrow,narrow.current_type.unwrap()).unwrap();
    let text=emit::emit_file(&RustFile {items:vec![RustItem::Function(super::super::lower_method(narrow.program,owner,method,narrow))]});
    assert_eq!(text.matches("narrow(0)").count(),1,"{text}");
    assert!(text.contains("narrow(0)? as i32") && text.contains("1i32.wrapping_neg()"),
        "effectful nonbuffer byte return also completes before numeric promotion: {text}");
}

#[test]
fn native_factory_joins_actual_instance_initializer_frame_and_rejects_edits() {
    let source = r#"class P {
 java.nio.ByteBuffer value;
 { value = java.nio.ByteBuffer.allocate(1); }
 static int anchor(){return 0;}
}"#;
    let batch = prepared_original_batch(vec![("P.java", source)]);
    let (base, env, _) = prepared_batch_method(batch, "P", "anchor");
    let owner = find_context_type_decl_by_erased_name(base, "P").unwrap();
    let initializer = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::InstanceInitializer(initializer) => Some(initializer),
            _ => None,
        })
        .expect("actual instance initializer");
    let frame = initializer.analysis_frame();
    let proof =
        crate::original_java_authority::current_initializer_scope(base.program, owner, initializer)
            .expect("owned current initializer proof");
    let ctx = LowerCtx {
        current_method_decl: Some(frame),
        current_method: Some(&frame.name),
        current_constructor_decl: None,
        current_initializer_type_scope: Some(InitializerLowerTypeScope {
            owner,
            frame,
            proof: Some(proof),
        }),
        ..base
    };
    let Stmt::Assign {
        value:
            Expr::Call {
                receiver: Some(receiver),
                name,
                args,
                resolved,
                ..
            },
        ..
    } = &frame.body.as_ref().unwrap().statements[0]
    else {
        panic!("initializer factory")
    };
    assert!(plan(Some(receiver), name, args, resolved.as_ref(), &env, ctx).is_some());
    assert_eq!(assert_native_factories(ctx, &env, frame), 1);
    let mut edited = frame.clone();
    edited
        .body
        .as_mut()
        .unwrap()
        .statements
        .push(Stmt::Return(None));
    assert!(
        plan(
            Some(receiver),
            name,
            args,
            resolved.as_ref(),
            &env,
            LowerCtx {
                current_method_decl: Some(&edited),
                ..ctx
            }
        )
        .is_none(),
        "same initializer ID does not authorize an edited emitting body"
    );
    assert!(
        plan(
            Some(receiver),
            name,
            args,
            resolved.as_ref(),
            &env,
            LowerCtx {
                current_method_decl: Some(&edited),
                current_initializer_type_scope: Some(InitializerLowerTypeScope {
                    owner,
                    frame: &edited,
                    proof: Some(proof)
                }),
                ..ctx
            }
        )
        .is_none(),
        "a detached initializer frame cannot borrow an actual scope proof"
    );
    assert!(
        plan(
            Some(receiver),
            name,
            args,
            resolved.as_ref(),
            &env,
            LowerCtx {
                current_initializer_type_scope: Some(InitializerLowerTypeScope {
                    owner,
                    frame,
                    proof: None
                }),
                ..ctx
            }
        )
        .is_none()
    );
}

#[test]
fn original_character_array_wrap_uses_the_retained_array_factory() {
    let batch = prepared_original_batch(vec![("CharacterFactories.java", r#"
        class CharacterFactories {
            static java.nio.CharBuffer whole(char[] input) {
                return java.nio.CharBuffer.wrap(input);
            }
            static java.nio.CharBuffer ranged(char[] input) {
                return java.nio.CharBuffer.wrap(input, 1, 2);
            }
            static java.nio.CharBuffer sequence(CharSequence input) {
                return java.nio.CharBuffer.wrap(input);
            }
        }
    "#)]);
    for (method_name, expected) in [
        ("whole", Some("CharBuffer::wrap")),
        ("ranged", Some("CharBuffer::wrap_range")),
        ("sequence", None),
    ] {
        let (ctx, env, method) = prepared_batch_method(batch, "CharacterFactories", method_name);
        let Stmt::Return(Some(expr @ Expr::Call { receiver: Some(receiver), name, args, resolved, .. })) =
            &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("original CharBuffer.wrap");
        };
        let prepared = ctx.prepared_original_types.unwrap();
        let storage_factory = crate::native_byte_buffer_factory::in_program(
            expr, ctx.current_type.unwrap(), ctx.program, prepared, ctx.facts,
        );
        let emission_factory = plan(Some(receiver), name, args, resolved.as_ref(), &env, ctx);
        if let Some(expected) = expected {
            assert_eq!(storage_factory.unwrap().owner(), "java.nio.CharBuffer");
            assert!(matches!(emission_factory,
                Some(CallTargetPlan::ExternalFacadeReceiver {
                    rust_path, receiver_type, receiver_abi: ReceiverAbi::AssociatedFunction, ..
                }) if rust_path == expected && receiver_type == "java.nio.CharBuffer"
            ));
        } else {
            assert!(storage_factory.is_none());
            assert!(emission_factory.is_none());
        }
    }
}
