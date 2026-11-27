use new_java2rust::java_ir::{
    BinaryOp, ConstructorInvocationKind, Expr, JavaType, Literal, Member, Modifier, PrimitiveType,
    Stmt, UnaryOp, WildcardBound,
};
use new_java2rust::parser::parse_java_source;
use new_java2rust::{facts::FactSet, resolve};

fn fixture(path: &str) -> String {
    std::fs::read_to_string(std::path::Path::new("examples/java").join(path)).unwrap()
}

#[test]
fn all_fixtures_parse_without_reader_fallback_nodes() {
    let mut paths = Vec::new();
    collect_java_files(std::path::Path::new("examples/java"), &mut paths);
    paths.sort();

    let mut failures = Vec::new();
    for path in paths {
        let source = std::fs::read_to_string(&path).unwrap();
        let parsed = parse_java_source(&source);
        let mut fallbacks = Vec::new();
        for ty in &parsed.program.types {
            for member in &ty.members {
                collect_member_fallbacks(member, &mut fallbacks);
            }
        }
        if !fallbacks.is_empty() {
            failures.push(format!("{}: {}", path.display(), fallbacks.join(", ")));
        }
    }

    assert!(
        failures.is_empty(),
        "reader fallback nodes remain:\n{}",
        failures.join("\n")
    );
}

#[test]
fn parses_compound_assignment_inside_anonymous_functional_body() {
    let source = r#"
interface Counter { int add(int value); }
class Holder {
    Counter make() {
        return new Counter() {
            int total = 1;
            public int add(int value) { this.total += value; return total; }
        };
    }
}
"#;
    let parsed = parse_java_source(source);
    let holder = parsed
        .program
        .types
        .iter()
        .find(|ty| ty.name == "Holder")
        .unwrap();
    let make = holder
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "make" => Some(method),
            _ => None,
        })
        .unwrap();
    let Some(Stmt::Return(Some(Expr::New {
        body: Some(body), ..
    }))) = make.body.as_ref().and_then(|body| body.statements.first())
    else {
        panic!("unexpected make body: {make:#?}");
    };
    let add = body
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "add" => Some(method),
            _ => None,
        })
        .unwrap();
    assert!(
        matches!(
            add.body.as_ref().map(|body| body.statements.as_slice()),
            Some([
                Stmt::Assign {
                    target: Expr::FieldAccess(receiver, field, _),
                    value: Expr::Binary { op: BinaryOp::Add, .. },
                },
                Stmt::Return(Some(Expr::Var(returned, _))),
            ]) if matches!(receiver.as_ref(), Expr::This) && field == "total" && returned == "total"
        ),
        "{add:#?}"
    );

    let resolved = resolve::resolve_program_with_source_program_and_facts(
        &parsed.program,
        parsed.diagnostics.clone(),
        &parsed.program,
        &FactSet::default(),
    );
    let holder = resolved
        .program
        .types
        .iter()
        .find(|ty| ty.name == "Holder")
        .unwrap();
    let make = holder
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "make" => Some(method),
            _ => None,
        })
        .unwrap();
    let Some(Stmt::Return(Some(Expr::New {
        body: Some(body), ..
    }))) = make.body.as_ref().and_then(|body| body.statements.first())
    else {
        panic!("unexpected resolved make body: {make:#?}");
    };
    let add = body
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "add" => Some(method),
            _ => None,
        })
        .unwrap();
    assert!(
        matches!(
            add.body.as_ref().map(|body| body.statements.as_slice()),
            Some([
                Stmt::Assign {
                    target: Expr::FieldAccess(receiver, field, _),
                    value: Expr::Binary { op: BinaryOp::Add, .. },
                },
                Stmt::Return(Some(Expr::Var(returned, _))),
            ]) if matches!(receiver.as_ref(), Expr::This) && field == "total" && returned == "total"
        ),
        "{add:#?}"
    );
}

#[test]
fn parses_package_and_imports_from_fixture() {
    let parsed = parse_java_source(&fixture("06-stdlib/CollectionsUse.java"));
    assert_eq!(parsed.program.package.as_deref(), Some("examples.stdlib"));
    assert!(
        parsed
            .program
            .imports
            .iter()
            .any(|import| import.path == "java.util.HashMap")
    );
    assert!(
        parsed
            .program
            .imports
            .iter()
            .any(|import| import.path == "java.util.List")
    );
}

#[test]
fn parses_chained_method_invocation_receiver_as_call() {
    let parsed = parse_java_source(
        r#"
import java.util.HashMap;

class MapKeySetSize {
    int count(HashMap<String, Object> values) {
        return values.keySet().size();
    }
}
"#,
    );
    let ty = &parsed.program.types[0];
    let method = ty
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "count" => Some(method),
            _ => None,
        })
        .unwrap();
    let body = method.body.as_ref().unwrap();
    let Stmt::Return(Some(Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    })) = &body.statements[0]
    else {
        panic!("expected outer size call, got {:?}", body.statements[0]);
    };
    assert_eq!(name, "size");
    assert!(args.is_empty());
    let Expr::Call {
        receiver: Some(map_receiver),
        name,
        args,
        ..
    } = receiver.as_ref()
    else {
        panic!("expected keySet call receiver, got {receiver:?}");
    };
    assert_eq!(name, "keySet");
    assert!(args.is_empty());
    assert!(matches!(map_receiver.as_ref(), Expr::Var(name, _) if name == "values"));
}

#[test]
fn parses_simple_class_members() {
    let parsed = parse_java_source(&fixture("04-objects/SimpleClass.java"));
    let ty = &parsed.program.types[0];
    assert_eq!(ty.name, "SimpleClass");
    assert_eq!(
        ty.members
            .iter()
            .filter(|member| matches!(member, Member::Field(_)))
            .count(),
        2
    );
    assert_eq!(
        ty.members
            .iter()
            .filter(|member| matches!(member, Member::Constructor(_)))
            .count(),
        1
    );
    assert_eq!(
        ty.members
            .iter()
            .filter(|member| matches!(member, Member::Method(_)))
            .count(),
        2
    );
}

#[test]
fn callable_params_preserve_unescaped_source_names() {
    let parsed = parse_java_source(
        r#"
class CallableNames {
    int run(int self, int self__) { return self + self__; }
}
"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let method = parsed.program.types[0]
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "run" => Some(method),
            _ => None,
        })
        .expect("run method should parse");

    assert_eq!(method.params[0].name, "self__");
    assert_eq!(method.params[0].source_name, "self");
    assert_eq!(method.params[1].name, "self__");
    assert_eq!(method.params[1].source_name, "self__");
}

#[test]
fn callable_local_bindings_preserve_unescaped_source_names() {
    let parsed = parse_java_source(
        r#"
class CallableNames {
    int run() {
        int self = 1;
        int self__ = 2;
        return self + self__;
    }
}
"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let body = parsed.program.types[0]
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "run" => method.body.as_ref(),
            _ => None,
        })
        .expect("run body should parse");

    let Stmt::VarDecl {
        name: first_name,
        source_name: first_source_name,
        ..
    } = &body.statements[0]
    else {
        panic!("expected first local declaration");
    };
    let Stmt::VarDecl {
        name: second_name,
        source_name: second_source_name,
        ..
    } = &body.statements[1]
    else {
        panic!("expected second local declaration");
    };

    assert_eq!(first_name, "self__");
    assert_eq!(first_source_name, "self");
    assert_eq!(second_name, "self__");
    assert_eq!(second_source_name, "self__");
}

#[test]
fn callable_loop_and_lambda_bindings_preserve_unescaped_source_names() {
    let parsed = parse_java_source(
        r#"
import java.util.List;
class CallableNames {
    void run(List<Integer> xs) {
        for (int self : xs) {
            xs.forEach(self__ -> self__ + self);
        }
    }
}
"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let body = parsed.program.types[0]
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "run" => method.body.as_ref(),
            _ => None,
        })
        .expect("run body should parse");

    let Stmt::EnhancedFor {
        var_name,
        source_var_name,
        body,
        ..
    } = &body.statements[0]
    else {
        panic!("expected enhanced-for statement");
    };
    assert_eq!(var_name, "self__");
    assert_eq!(source_var_name, "self");

    let Stmt::Expr(Expr::Call { args, .. }) = &body.statements[0] else {
        panic!("expected forEach call");
    };
    let Expr::Lambda { params, .. } = &args[0] else {
        panic!("expected lambda argument");
    };
    assert_eq!(params[0].name, "self__");
    assert_eq!(params[0].source_name, "self__");
}

#[test]
fn parses_annotated_nested_class_members() {
    let parsed = parse_java_source(
        r#"
class Outer {
    @SerializableShape(Outer.Inner.class)
    public static final class Inner {
        public final static int SENTINEL = 7;
    }
}
"#,
    );

    let outer = &parsed.program.types[0];
    let inner = outer
        .members
        .iter()
        .find_map(|member| match member {
            Member::Type(ty) if ty.name == "Inner" => Some(ty),
            _ => None,
        })
        .expect("expected annotated nested class to be parsed");

    assert!(inner.modifiers.contains(&Modifier::Static));
    assert!(inner.members.iter().any(|member| matches!(
        member,
        Member::Field(field)
            if field.name == "SENTINEL" && field.modifiers.contains(&Modifier::Static)
    )));
}

#[test]
fn parses_multidimensional_array_field_type_with_initializer() {
    let parsed = parse_java_source(
        r#"
class MatrixHolder {
    private static final int ROWS = 2;
    private int max = 0;
    private final long[][] totals = new long[ROWS][max];
}
"#,
    );
    let ty = &parsed.program.types[0];
    let totals = ty
        .members
        .iter()
        .find_map(|member| match member {
            Member::Field(field) if field.name == "totals" => Some(field),
            _ => None,
        })
        .expect("expected totals field");

    assert_eq!(
        totals.ty,
        JavaType::Array(Box::new(JavaType::Array(Box::new(JavaType::Primitive(
            PrimitiveType::Long
        )))))
    );
}

#[test]
fn parses_argument_list_comments_without_extra_arguments() {
    let parsed = parse_java_source(
        r#"
class ArgumentCommentParsing {
    Product make(Source source, double[][][] values) {
        return new Product(
                source.alleles,
                source.samples,
                source.evidence,
                null, // comment about the null placeholder
                values);
    }
}
"#,
    );

    let ty = &parsed.program.types[0];
    let method = ty
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "make" => Some(method),
            _ => None,
        })
        .unwrap();
    let body = method.body.as_ref().unwrap();
    let Stmt::Return(Some(Expr::New { args, .. })) = &body.statements[0] else {
        panic!("expected constructor return");
    };

    assert_eq!(args.len(), 5);
    assert!(matches!(args[3], Expr::Literal(Literal::Null)));
}

#[test]
fn parses_cast_to_qualified_generic_inner_type() {
    let parsed = parse_java_source(
        r#"
class Tree<T> {
    abstract class IteratorBase {}

    boolean same(Object obj) {
        return ((Tree<?>.IteratorBase)obj).equals(this);
    }
}
"#,
    );
    let ty = &parsed.program.types[0];
    let method = ty
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "same" => Some(method),
            _ => None,
        })
        .unwrap();
    let body = method.body.as_ref().unwrap();
    let Stmt::Return(Some(Expr::Call {
        receiver: Some(receiver),
        ..
    })) = &body.statements[0]
    else {
        panic!("expected call on cast receiver");
    };
    let Expr::Cast { ty, .. } = receiver.as_ref() else {
        panic!("expected cast receiver");
    };
    assert_eq!(
        ty,
        &JavaType::Named {
            name: "IteratorBase".to_string(),
            args: Vec::new(),
        }
    );
}

#[test]
fn parses_package_qualified_class_literal_type_identity() {
    let parsed = parse_java_source(
        r#"
class ClassLiteralPackageIdentity {
    Object literal() {
        return a.Item.class;
    }
}
"#,
    );
    let ty = &parsed.program.types[0];
    let method = ty
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "literal" => Some(method),
            _ => None,
        })
        .unwrap();
    let body = method.body.as_ref().unwrap();
    let Stmt::Return(Some(Expr::ClassLiteral(JavaType::Named { name, args }, _))) =
        &body.statements[0]
    else {
        panic!("expected package-qualified class literal");
    };

    assert_eq!(name, "a.Item");
    assert!(args.is_empty());
}

#[test]
fn parses_casted_condition_as_ternary_condition() {
    let parsed = parse_java_source(
        r#"
class CastedConditionTernary {
    String show(Object value) {
        return (Boolean) value ? "" : null;
    }
}
"#,
    );
    let ty = &parsed.program.types[0];
    let method = ty
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "show" => Some(method),
            _ => None,
        })
        .unwrap();
    let body = method.body.as_ref().unwrap();
    let Stmt::Return(Some(Expr::Ternary {
        origin: _,
        condition,
        then_expr,
        else_expr,
    })) = &body.statements[0]
    else {
        panic!("expected casted condition ternary");
    };
    let Expr::Cast { ty, expr, .. } = condition.as_ref() else {
        panic!("expected casted condition");
    };
    assert_eq!(
        ty,
        &JavaType::Named {
            name: "Boolean".to_string(),
            args: Vec::new(),
        }
    );
    assert!(matches!(expr.as_ref(), Expr::Var(name, _) if name == "value"));
    assert!(
        matches!(then_expr.as_ref(), Expr::Literal(Literal::String(value)) if value.is_empty())
    );
    assert!(matches!(else_expr.as_ref(), Expr::Literal(Literal::Null)));
}

#[test]
fn parses_varargs_parameters_as_array_params() {
    let parsed = parse_java_source(
        r#"
class VarargsParameters {
    VarargsParameters(String... names) {}

    void record(Object... values) {}
}
"#,
    );

    let ty = &parsed.program.types[0];
    let constructor = ty
        .members
        .iter()
        .find_map(|member| match member {
            Member::Constructor(constructor) => Some(constructor),
            _ => None,
        })
        .unwrap();
    assert!(constructor.params[0].is_varargs);
    assert_eq!(
        constructor.params[0].ty,
        JavaType::Array(Box::new(JavaType::String))
    );

    let method = ty
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) => Some(method),
            _ => None,
        })
        .unwrap();
    assert!(method.params[0].is_varargs);
    assert_eq!(
        method.params[0].ty,
        JavaType::Array(Box::new(JavaType::Named {
            name: "Object".to_string(),
            args: Vec::new(),
        }))
    );
}

#[test]
fn parses_instanceof_type_pattern_binding() {
    let parsed = parse_java_source(
        r#"
class InstanceofPatternBinding {
    int run(Object o) {
        if (o instanceof String s) {
            return s.length();
        }
        return 0;
    }
}
"#,
    );
    let ty = &parsed.program.types[0];
    let method = ty
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "run" => Some(method),
            _ => None,
        })
        .unwrap();
    let body = method.body.as_ref().unwrap();
    let Stmt::If { condition, .. } = &body.statements[0] else {
        panic!("expected if statement");
    };
    let Expr::InstanceOf { ty, binding, .. } = condition else {
        panic!("expected instanceof condition");
    };

    assert_eq!(ty, &JavaType::String);
    assert_eq!(binding.as_deref(), Some("s"));
}

#[test]
fn parses_varargs_parameter_after_fixed_parameter() {
    let parsed = parse_java_source(
        r#"
class MultiParameterVarargs {
    void join(CharSequence separator, Object... values) {}
}
"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);

    let method = parsed.program.types[0]
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "join" => Some(method),
            _ => None,
        })
        .unwrap();

    assert_eq!(method.params.len(), 2);
    assert_eq!(
        method.params[0].ty,
        JavaType::Named {
            name: "CharSequence".to_string(),
            args: Vec::new(),
        }
    );
    assert!(method.params[1].is_varargs);
    assert_eq!(
        method.params[1].ty,
        JavaType::Array(Box::new(JavaType::Named {
            name: "Object".to_string(),
            args: Vec::new(),
        }))
    );
}

#[test]
fn parses_array_cast_type_with_dimensions() {
    let parsed = parse_java_source(
        r#"
class ArrayCastType {
    void run(String[] columns) {
        Object value = (Object[]) columns;
    }
}
"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);

    let body = parsed.program.types[0]
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "run" => method.body.as_ref(),
            _ => None,
        })
        .unwrap();
    let Stmt::VarDecl {
        initializer: Some(Expr::Cast { ty, .. }),
        ..
    } = &body.statements[0]
    else {
        panic!("expected cast initializer");
    };

    assert_eq!(
        ty,
        &JavaType::Array(Box::new(JavaType::Named {
            name: "Object".to_string(),
            args: Vec::new(),
        }))
    );
}

#[test]
fn parses_generic_primitive_array_type_arguments() {
    let parsed = parse_java_source(
        r#"
class GenericPrimitiveArrayArgument {
    void run() {
        List<double[]> values = null;
    }
}
"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);

    let method = parsed.program.types[0]
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "run" => Some(method),
            _ => None,
        })
        .unwrap();
    let Stmt::VarDecl { ty, .. } = &method.body.as_ref().unwrap().statements[0] else {
        panic!("expected generic primitive array variable declaration");
    };

    assert_eq!(
        *ty,
        JavaType::Named {
            name: "List".to_string(),
            args: vec![JavaType::Array(Box::new(JavaType::Primitive(
                PrimitiveType::Double,
            )))],
        }
    );
}

#[test]
fn parses_ternary_return_expression() {
    let parsed = parse_java_source(&fixture("01-expressions/ExpressionPrecedence.java"));
    let method = parsed.program.types[0]
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) => Some(method),
            _ => None,
        })
        .unwrap();
    let body = method.body.as_ref().unwrap();
    assert!(body.statements.iter().any(|stmt| {
        matches!(
            stmt,
            Stmt::Return(Some(Expr::Ternary {
                origin: _,
                condition: _,
                then_expr: _,
                else_expr: _
            }))
        )
    }));
}

#[test]
fn parses_prefix_unary_expressions() {
    let negative = parse_java_source(&fixture("02-control-flow/LabeledContinue.java"));
    assert!(program_has_unary(&negative.program, UnaryOp::Neg));

    let not = parse_java_source(&fixture("06-stdlib/StreamsCollect.java"));
    assert!(program_has_unary(&not.program, UnaryOp::Not));
}

#[test]
fn parses_labeled_for_statement_without_deleting_loop() {
    let parsed = parse_java_source(&fixture("02-control-flow/LabeledContinue.java"));
    let method = first_method(&parsed.program.types[0]);
    let body = method.body.as_ref().unwrap();

    assert!(body.statements.iter().any(|stmt| {
        matches!(
            stmt,
            Stmt::For {
                label: Some(label),
                ..
            } if label == "outer"
        )
    }));
}

#[test]
fn parses_character_literals_as_typed_literals() {
    let parsed = parse_java_source(
        r#"
class CharacterLiteralUse {
    void run() {
        accept(',');
        accept('\t');
    }
}
"#,
    );

    let body = parsed.program.types[0]
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "run" => method.body.as_ref(),
            _ => None,
        })
        .unwrap();
    let chars = body
        .statements
        .iter()
        .filter_map(|stmt| match stmt {
            Stmt::Expr(Expr::Call { args, .. }) => match args.first() {
                Some(Expr::Literal(Literal::Char(ch))) => Some(*ch),
                _ => None,
            },
            _ => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(chars, vec![',', '\t']);
}

#[test]
fn parses_bitwise_binary_expressions_as_structured_ops() {
    let parsed = parse_java_source(
        r#"
class BitwiseExpressions {
    int masked(byte left, byte right) {
        return (left & 0xFF) | (right ^ 3);
    }
}

"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);

    let method = first_method(&parsed.program.types[0]);
    let Stmt::Return(Some(Expr::Binary {
        op: BinaryOp::BitOr,
        left,
        right,
    })) = &method.body.as_ref().unwrap().statements[0]
    else {
        panic!("expected top-level bitwise or expression");
    };
    assert!(matches!(
        left.as_ref(),
        Expr::Binary {
            op: BinaryOp::BitAnd,
            ..
        }
    ));
    assert!(matches!(
        right.as_ref(),
        Expr::Binary {
            op: BinaryOp::BitXor,
            ..
        }
    ));
}

#[test]
fn parses_integral_complement_as_structured_unary_op() {
    let parsed = parse_java_source(
        r#"
class IntegralComplement {
    int clearLowBits(int value) {
        return value & ~3;
    }
}
"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);

    let method = first_method(&parsed.program.types[0]);
    let Stmt::Return(Some(Expr::Binary {
        op: BinaryOp::BitAnd,
        right,
        ..
    })) = &method.body.as_ref().unwrap().statements[0]
    else {
        panic!("expected bitwise-and expression");
    };
    assert!(matches!(
        right.as_ref(),
        Expr::Unary {
            op: UnaryOp::BitNot,
            expr,
        } if matches!(expr.as_ref(), Expr::Literal(Literal::Int(3)))
    ));
}

#[test]
fn parses_unsigned_right_shift_distinct_from_arithmetic_shift() {
    let parsed = parse_java_source(
        r#"
class UnsignedRightShiftParsing {
    int arithmetic(int value) {
        return value >> 8;
    }

    int unsigned(int value) {
        return value >>> 8;
    }

    int compound(int value) {
        value >>>= 8;
        return value;
    }
}
"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);

    let methods = parsed.program.types[0]
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Method(method) => Some(method),
            _ => None,
        })
        .collect::<Vec<_>>();
    let arithmetic = methods
        .iter()
        .find(|method| method.name == "arithmetic")
        .unwrap();
    let unsigned = methods
        .iter()
        .find(|method| method.name == "unsigned")
        .unwrap();
    let compound = methods
        .iter()
        .find(|method| method.name == "compound")
        .unwrap();

    assert!(matches!(
        &arithmetic.body.as_ref().unwrap().statements[0],
        Stmt::Return(Some(Expr::Binary {
            op: BinaryOp::Shr,
            ..
        }))
    ));
    assert!(matches!(
        &unsigned.body.as_ref().unwrap().statements[0],
        Stmt::Return(Some(Expr::Binary {
            op: BinaryOp::UShr,
            ..
        }))
    ));
    assert!(matches!(
        &compound.body.as_ref().unwrap().statements[0],
        Stmt::Assign {
            value: Expr::Binary {
                op: BinaryOp::UShr,
                ..
            },
            ..
        }
    ));
}

fn program_has_unary(program: &new_java2rust::java_ir::Program, op: UnaryOp) -> bool {
    program.types.iter().any(|ty| {
        ty.members.iter().any(|member| match member {
            Member::Method(method) => method
                .body
                .as_ref()
                .is_some_and(|body| block_has_unary(body, op)),
            Member::Constructor(constructor) => constructor
                .body
                .as_ref()
                .is_some_and(|body| block_has_unary(body, op)),
            Member::Type(ty) => program_has_unary(
                &new_java2rust::java_ir::Program { initializer_type_context: None,
                    package: None,
                    imports: Vec::new(),
                    types: vec![ty.clone()],
                },
                op,
            ),
            _ => false,
        })
    })
}

#[test]
fn parses_classic_for_loop() {
    let parsed = parse_java_source(&fixture("02-control-flow/LoopsAndBranches.java"));
    let method = parsed.program.types[0]
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) => Some(method),
            _ => None,
        })
        .unwrap();
    assert!(
        method
            .body
            .as_ref()
            .unwrap()
            .statements
            .iter()
            .any(|stmt| matches!(stmt, Stmt::For { .. }))
    );
}

#[test]
fn parses_wildcard_bounds_as_structured_types() {
    let wildcard = parse_java_source(&fixture("05-types/WildcardBounds.java"));
    assert!(!wildcard.diagnostics.has_code("unsupported_wildcard"));
    let ty = &wildcard.program.types[0];
    let read_extends = ty
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "readExtends" => Some(method),
            _ => None,
        })
        .unwrap();
    assert!(matches!(
        &read_extends.params[0].ty,
        JavaType::Named { name, args }
            if name == "List"
                && matches!(
                    args.as_slice(),
                    [JavaType::Wildcard(Some(WildcardBound::Extends(bound)))]
                        if matches!(bound.as_ref(), JavaType::Named { name, .. } if name == "Number")
                )
    ));
    let write_super = ty
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "writeSuper" => Some(method),
            _ => None,
        })
        .unwrap();
    assert!(matches!(
        &write_super.params[0].ty,
        JavaType::Named { name, args }
            if name == "List"
                && matches!(
                    args.as_slice(),
                    [JavaType::Wildcard(Some(WildcardBound::Super(bound)))]
                        if matches!(bound.as_ref(), JavaType::Named { name, .. } if name == "Integer")
                )
    ));
}

#[test]
fn parses_annotated_generic_type_arguments_as_structured_types() {
    let parsed = parse_java_source(
        r#"
class AnnotatedTypes {
    java.util.List<@NonNull String> names;
}
"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);

    let field = parsed.program.types[0]
        .members
        .iter()
        .find_map(|member| match member {
            Member::Field(field) if field.name == "names" => Some(field),
            _ => None,
        })
        .unwrap();

    assert!(matches!(
        &field.ty,
        JavaType::Named { name, args }
            if name == "List" && matches!(args.as_slice(), [JavaType::String])
    ));
}

#[test]
fn parses_scoped_generic_type_name_with_current_suffix_behavior() {
    let parsed = parse_java_source(
        r#"
class ScopedTypes {
    java.util.Map.Entry<String, Integer> entry;
}
"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);

    let field = parsed.program.types[0]
        .members
        .iter()
        .find_map(|member| match member {
            Member::Field(field) if field.name == "entry" => Some(field),
            _ => None,
        })
        .unwrap();

    assert!(matches!(
        &field.ty,
        JavaType::Named { name, args }
            if name == "Map.Entry"
                && matches!(
                    args.as_slice(),
                    [JavaType::String, JavaType::Named { name, args }]
                        if name == "Integer" && args.is_empty()
                )
    ));
}

#[test]
fn parses_switch_statement_cases() {
    let parsed = parse_java_source(&fixture("02-control-flow/SwitchFallthrough.java"));
    let method = first_method(&parsed.program.types[0]);
    assert!(
        method
            .body
            .as_ref()
            .unwrap()
            .statements
            .iter()
            .any(|stmt| matches!(stmt, Stmt::Switch { cases, .. } if cases.len() == 4))
    );
}

#[test]
fn parses_try_catch_finally_statement() {
    let parsed = parse_java_source(&fixture("06-stdlib/TryCatchFinally.java"));
    assert!(!parsed.diagnostics.has_code("unsupported_exceptions"));
    assert!(!parsed.diagnostics.has_code("unsupported_finally"));
    let method = first_method(&parsed.program.types[0]);
    assert!(
        method
            .body
            .as_ref()
            .unwrap()
            .statements
            .iter()
            .any(|stmt| matches!(
                stmt,
                Stmt::Try {
                    catches,
                    finally_block: Some(_),
                    ..
                } if catches.len() == 1
            ))
    );
}

#[test]
fn parses_multi_catch_types() {
    let parsed = parse_java_source(&fixture("06-stdlib/MultiCatch.java"));
    assert!(!parsed.diagnostics.has_code("unsupported_exceptions"));
    let method = first_method(&parsed.program.types[0]);
    let try_stmt = method
        .body
        .as_ref()
        .unwrap()
        .statements
        .iter()
        .find_map(|stmt| match stmt {
            Stmt::Try { catches, .. } => catches.first(),
            _ => None,
        })
        .unwrap();

    assert_eq!(try_stmt.name, "ex");
    assert_eq!(try_stmt.source_name, "ex");
    assert_eq!(
        try_stmt.types,
        vec![
            JavaType::Named {
                name: "NumberFormatException".to_string(),
                args: Vec::new()
            },
            JavaType::Named {
                name: "NullPointerException".to_string(),
                args: Vec::new()
            }
        ]
    );
}

#[test]
fn catch_params_preserve_unescaped_source_name() {
    let parsed = parse_java_source(
        r#"
        class CatchKeywordParam {
            String run() {
                try {
                    return "ok";
                } catch (RuntimeException crate) {
                    return crate.toString();
                }
            }
        }
        "#,
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let method = first_method(&parsed.program.types[0]);
    let catch = method
        .body
        .as_ref()
        .unwrap()
        .statements
        .iter()
        .find_map(|stmt| match stmt {
            Stmt::Try { catches, .. } => catches.first(),
            _ => None,
        })
        .unwrap();

    assert_eq!(catch.name, "crate__");
    assert_eq!(catch.source_name, "crate");
}

#[test]
fn parses_try_with_resources_declarations() {
    let parsed = parse_java_source(&fixture("06-stdlib/TryWithResources.java"));
    let method = first_method(&parsed.program.types[0]);
    let resources = method
        .body
        .as_ref()
        .unwrap()
        .statements
        .iter()
        .find_map(|stmt| match stmt {
            Stmt::Try { resources, .. } => Some(resources),
            _ => None,
        })
        .unwrap();

    assert_eq!(resources.len(), 2);
    assert!(matches!(
        &resources[0],
        Stmt::VarDecl {
            ty: JavaType::Named { name, .. },
            name: resource_name,
            initializer: Some(Expr::Call { name: method, .. }),
            ..
        } if name == "BufferedReader" && resource_name == "reader" && method == "newBufferedReader"
    ));
    assert!(matches!(
        &resources[1],
        Stmt::VarDecl {
            ty: JavaType::Named { name, .. },
            name: resource_name,
            initializer: Some(Expr::Call { name: method, .. }),
            ..
        } if name == "Closeable" && resource_name == "audit" && method == "open"
    ));
}

#[test]
fn parses_method_type_parameter_bounds() {
    let parsed = parse_java_source(
        r#"
class Holder {
    <T extends Base> T first(T value) {
        return value;
    }
}
"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);

    let method = first_method(&parsed.program.types[0]);
    assert_eq!(method.type_params, vec!["T"]);
    assert!(matches!(
        method.type_param_bounds.as_slice(),
        [Some(JavaType::Named { name, args })] if name == "Base" && args.is_empty()
    ));
}

#[test]
fn parses_generic_type_parameter_bound_arguments() {
    let parsed = parse_java_source(
        r#"
class Holder {
    <T extends Comparable<T>> T first(T value) {
        return value;
    }
}
"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);

    let method = first_method(&parsed.program.types[0]);
    assert_eq!(method.type_params, vec!["T"]);
    assert!(matches!(
        method.type_param_bounds.as_slice(),
        [Some(JavaType::Named { name, args })]
            if name == "Comparable"
                && matches!(
                    args.as_slice(),
                    [JavaType::Named { name, args }] if name == "T" && args.is_empty()
                )
    ));
}

#[test]
fn parses_all_intersection_type_parameter_bounds() {
    let parsed = parse_java_source(
        r#"
class Holder {
    <T extends First & Second> T first(T value) {
        return value;
    }
}
"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);

    let method = first_method(&parsed.program.types[0]);
    assert_eq!(method.type_params, vec!["T"]);
    assert_eq!(
        method.type_param_bounds,
        vec![Some(JavaType::Intersection(vec![
            JavaType::Named {
                name: "First".to_string(),
                args: Vec::new(),
            },
            JavaType::Named {
                name: "Second".to_string(),
                args: Vec::new(),
            },
        ]))]
    );
}

#[test]
fn parses_static_method_type_parameters_after_modifiers() {
    let parsed = parse_java_source(
        r#"
class Holder {
    static <T> Box<T> wrap(Iterable<T> values) {
        return null;
    }
}
"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);

    let method = first_method(&parsed.program.types[0]);
    assert_eq!(method.type_params, vec!["T"]);
    assert_eq!(method.type_param_bounds, vec![None]);
    assert_eq!(method.name, "wrap");
}

#[test]
fn parser_preserves_generic_implements_clause_arguments() {
    let parsed = parse_java_source(
        r#"
class Source<V> implements Iterable<Tuple2<Key, V>> {
}
"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);

    assert_eq!(
        parsed.program.types[0].implements,
        vec!["Iterable<Tuple2<Key, V>>"]
    );
}

#[test]
fn parser_does_not_treat_generic_return_type_as_method_type_parameters() {
    let parsed = parse_java_source(
        r#"
class Holder {
    List<Item> values() {
        return null;
    }
}
"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);

    let method = first_method(&parsed.program.types[0]);
    assert!(method.type_params.is_empty());
    assert!(method.type_param_bounds.is_empty());
}

#[test]
fn parser_splits_multi_declarator_local_variables_with_shared_type() {
    let parsed = parse_java_source(
        r#"
class Holder {
    void run() {
        final Item head = first(), tail = last();
    }
}
"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);

    let method = first_method(&parsed.program.types[0]);
    let statements = &method.body.as_ref().unwrap().statements;
    assert_eq!(statements.len(), 2);
    assert!(matches!(
        &statements[0],
        Stmt::VarDecl {
            ty: JavaType::Named { name, args },
            name: local_name,
            initializer: Some(Expr::Call { name: method_name, .. }),
            ..
        } if name == "Item" && args.is_empty() && local_name == "head" && method_name == "first"
    ));
    assert!(matches!(
        &statements[1],
        Stmt::VarDecl {
            ty: JavaType::Named { name, args },
            name: local_name,
            initializer: Some(Expr::Call { name: method_name, .. }),
            ..
        } if name == "Item" && args.is_empty() && local_name == "tail" && method_name == "last"
    ));
}

#[test]
fn parses_final_generic_try_resource_type_without_modifier_in_name() {
    let parsed = parse_java_source(
        r#"
class TryResourceGenericType {
    void run() {
        try (final Box<Item> box = new Box<>()) {
            box.use();
        }
    }
}
"#,
    );
    let method = first_method(&parsed.program.types[0]);
    let resources = method
        .body
        .as_ref()
        .unwrap()
        .statements
        .iter()
        .find_map(|stmt| match stmt {
            Stmt::Try { resources, .. } => Some(resources),
            _ => None,
        })
        .unwrap();

    assert!(matches!(
        &resources[0],
        Stmt::VarDecl {
            ty: JavaType::Named { name, args },
            name: resource_name,
            ..
        } if name == "Box"
            && matches!(args.as_slice(), [JavaType::Named { name, .. }] if name == "Item")
            && resource_name == "box"
    ));
}

#[test]
fn parses_lambda_arguments_in_stream_fixture() {
    let parsed = parse_java_source(&fixture("06-stdlib/StreamsUse.java"));
    let method = first_method(&parsed.program.types[0]);
    assert!(block_has_lambda(method.body.as_ref().unwrap()));
}

#[test]
fn parses_static_utility_method_receiver_as_identifier() {
    let parsed = parse_java_source(
        r#"
class StaticUtilityReceiverUse {
    void run(Collection<Integer> values) {
        median(Ints.toArray(values));
    }
}
"#,
    );

    let ty = &parsed.program.types[0];
    let body = ty
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "run" => method.body.as_ref(),
            _ => None,
        })
        .unwrap();
    let Stmt::Expr(Expr::Call { args, .. }) = &body.statements[0] else {
        panic!("expected outer method call");
    };
    let Expr::Call {
        receiver: Some(receiver),
        name,
        ..
    } = &args[0]
    else {
        panic!("expected inner static utility method call");
    };

    assert_eq!(name, "toArray");
    assert!(matches!(receiver.as_ref(), Expr::Var(owner, _) if owner == "Ints"));
}

#[test]
fn parses_interface_members_and_implements_list() {
    let parsed = parse_java_source(&fixture("04-objects/InterfaceDefault.java"));
    let interface = &parsed.program.types[0];
    assert_eq!(interface.name, "Named");
    assert!(
        interface
            .members
            .iter()
            .any(|member| matches!(member, Member::Method(method) if method.name == "name"))
    );

    let class = &parsed.program.types[1];
    assert_eq!(class.implements, vec!["Named"]);
}

#[test]
fn parses_interface_extends_as_hierarchy_edges() {
    let parsed = parse_java_source(
        r#"
interface Left {}
interface Right {}
interface Child extends Left, Right {}
"#,
    );
    let interface = &parsed.program.types[2];

    assert_eq!(interface.name, "Child");
    assert_eq!(interface.extends.as_deref(), Some("Left"));
    assert_eq!(interface.implements, vec!["Right"]);
}

#[test]
fn parses_sealed_interface_permits_list() {
    let parsed = parse_java_source(
        r#"
sealed interface Expr permits Add, Num {}
final class Add implements Expr {}
final class Num implements Expr {}
"#,
    );
    let interface = &parsed.program.types[0];

    assert_eq!(interface.name, "Expr");
    assert!(interface.modifiers.contains(&Modifier::Sealed));
    assert_eq!(
        interface.permits,
        vec!["Add".to_string(), "Num".to_string()]
    );
}

#[test]
fn parses_local_class_declaration() {
    let parsed = parse_java_source(&fixture("04-objects/LocalClassCapture.java"));
    let method = first_method(&parsed.program.types[0]);
    assert!(
        method
            .body
            .as_ref()
            .unwrap()
            .statements
            .iter()
            .any(|stmt| matches!(stmt, Stmt::LocalType(local) if local.name == "Adder"))
    );
}

#[test]
fn parses_constructor_delegation() {
    let parsed = parse_java_source(&fixture("03-methods/ConstructorOverloads.java"));
    let constructor = parsed.program.types[0]
        .members
        .iter()
        .find_map(|member| match member {
            Member::Constructor(constructor)
                if constructor.body.as_ref().is_some_and(|body| {
                    body.statements.iter().any(|stmt| {
                        matches!(
                            stmt,
                            Stmt::ConstructorInvocation {
                                kind: ConstructorInvocationKind::This,
                                ..
                            }
                        )
                    })
                }) =>
            {
                Some(constructor)
            }
            _ => None,
        })
        .unwrap();
    assert!(constructor.params.is_empty());
}

#[test]
fn parses_super_constructor_invocation_without_parser_diagnostic() {
    let parsed = parse_java_source(&fixture("04-objects/InheritanceAndSuper.java"));
    assert!(!parsed.diagnostics.has_code("unsupported_constructor_super"));
    let constructor = parsed.program.types[1]
        .members
        .iter()
        .find_map(|member| match member {
            Member::Constructor(constructor) => Some(constructor),
            _ => None,
        })
        .unwrap();

    assert!(matches!(
        constructor.body.as_ref().unwrap().statements.as_slice(),
        [Stmt::ConstructorInvocation {
            kind: ConstructorInvocationKind::Super,
            args,
            ..
        }] if matches!(args.as_slice(), [Expr::Var(name, _)] if name == "count")
    ));
}

#[test]
fn parses_anonymous_class_body() {
    let parsed = parse_java_source(&fixture("04-objects/AnonymousInterface.java"));
    let method = first_method(&parsed.program.types[0]);
    assert!(
        method
            .body
            .as_ref()
            .unwrap()
            .statements
            .iter()
            .any(|stmt| matches!(
                stmt,
                Stmt::Return(Some(Expr::New {
                    body: Some(members),
                    ..
                })) if members.iter().any(|member| matches!(
                    member,
                    Member::Method(method) if method.name == "test"
                ))
            ))
    );
}

fn first_method(ty: &new_java2rust::java_ir::TypeDecl) -> &new_java2rust::java_ir::MethodDecl {
    ty.members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) => Some(method),
            _ => None,
        })
        .unwrap()
}

fn collect_java_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_java_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "java") {
            out.push(path);
        }
    }
}

fn collect_member_fallbacks(member: &Member, out: &mut Vec<String>) {
    match member {
        Member::InstanceInitializer(initializer) => collect_block_fallbacks(initializer.body(), out),
        Member::Field(field) => {
            if let Some(expr) = &field.initializer {
                collect_expr_fallbacks(expr, out);
            }
        }
        Member::Method(method) => {
            if let Some(body) = &method.body {
                collect_block_fallbacks(body, out);
            }
        }
        Member::Constructor(constructor) => {
            if let Some(body) = &constructor.body {
                collect_block_fallbacks(body, out);
            }
        }
        Member::InstanceInitializer(initializer) => collect_block_fallbacks(initializer.body(), out),
        Member::Type(ty) => {
            for member in &ty.members {
                collect_member_fallbacks(member, out);
            }
        }
        Member::Unsupported { reason, .. } => out.push(format!("member unsupported: {reason}")),
    }
}

fn collect_block_fallbacks(block: &new_java2rust::java_ir::Block, out: &mut Vec<String>) {
    for stmt in &block.statements {
        collect_stmt_fallbacks(stmt, out);
    }
}

fn collect_stmt_fallbacks(stmt: &Stmt, out: &mut Vec<String>) {
    match stmt {
        Stmt::VarDecl { initializer, .. } => {
            if let Some(expr) = initializer {
                collect_expr_fallbacks(expr, out);
            }
        }
        Stmt::Assign { target, value } => {
            collect_expr_fallbacks(target, out);
            collect_expr_fallbacks(value, out);
        }
        Stmt::Expr(expr) | Stmt::Return(Some(expr)) | Stmt::Throw(expr) => {
            collect_expr_fallbacks(expr, out);
        }
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            collect_expr_fallbacks(condition, out);
            collect_block_fallbacks(then_block, out);
            if let Some(block) = else_block {
                collect_block_fallbacks(block, out);
            }
        }
        Stmt::While {
            condition, body, ..
        } => {
            collect_expr_fallbacks(condition, out);
            collect_block_fallbacks(body, out);
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            for stmt in init {
                collect_stmt_fallbacks(stmt, out);
            }
            if let Some(expr) = condition {
                collect_expr_fallbacks(expr, out);
            }
            for expr in update {
                collect_expr_fallbacks(expr, out);
            }
            collect_block_fallbacks(body, out);
        }
        Stmt::EnhancedFor { iterable, body, .. } => {
            collect_expr_fallbacks(iterable, out);
            collect_block_fallbacks(body, out);
        }
        Stmt::Switch { selector, cases } => {
            collect_expr_fallbacks(selector, out);
            for case in cases {
                for label in &case.labels {
                    if let new_java2rust::java_ir::SwitchLabel::Expr(expr) = label {
                        collect_expr_fallbacks(expr, out);
                    }
                }
                for stmt in &case.statements {
                    collect_stmt_fallbacks(stmt, out);
                }
            }
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            for resource in resources {
                collect_stmt_fallbacks(resource, out);
            }
            collect_block_fallbacks(body, out);
            for catch in catches {
                collect_block_fallbacks(&catch.body, out);
            }
            if let Some(block) = finally_block {
                collect_block_fallbacks(block, out);
            }
        }
        Stmt::LocalType(ty) => {
            for member in &ty.members {
                collect_member_fallbacks(member, out);
            }
        }
        Stmt::ConstructorInvocation { args, .. } => {
            for arg in args {
                collect_expr_fallbacks(arg, out);
            }
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            collect_block_fallbacks(block, out)
        }
        Stmt::Unsupported(reason) => out.push(format!("stmt unsupported: {reason}")),
        _ => {}
    }
}

fn collect_expr_fallbacks(expr: &Expr, out: &mut Vec<String>) {
    match expr {
        Expr::Raw(raw) => out.push(format!("expr raw: {raw}")),
        Expr::Unsupported { reason, .. } => out.push(format!("expr unsupported: {reason}")),
        Expr::FieldAccess(receiver, _, _) => collect_expr_fallbacks(receiver, out),
        Expr::ArrayAccess(array, index) => {
            collect_expr_fallbacks(array, out);
            collect_expr_fallbacks(index, out);
        }
        Expr::Binary { left, right, .. } => {
            collect_expr_fallbacks(left, out);
            collect_expr_fallbacks(right, out);
        }
        Expr::Unary { expr, .. } | Expr::Cast { expr, .. } | Expr::InstanceOf { expr, .. } => {
            collect_expr_fallbacks(expr, out);
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            collect_expr_fallbacks(condition, out);
            collect_expr_fallbacks(then_expr, out);
            collect_expr_fallbacks(else_expr, out);
        }
        Expr::Call { receiver, args, .. } => {
            if let Some(receiver) = receiver {
                collect_expr_fallbacks(receiver, out);
            }
            for arg in args {
                collect_expr_fallbacks(arg, out);
            }
        }
        Expr::New { args, body, .. } => {
            for arg in args {
                collect_expr_fallbacks(arg, out);
            }
            if let Some(members) = body {
                for member in members {
                    collect_member_fallbacks(member, out);
                }
            }
        }
        Expr::Lambda { body, .. } => match body {
            new_java2rust::java_ir::LambdaBody::Expr(expr) => collect_expr_fallbacks(expr, out),
            new_java2rust::java_ir::LambdaBody::Block(block) => collect_block_fallbacks(block, out),
        },
        _ => {}
    }
}

fn block_has_lambda(block: &new_java2rust::java_ir::Block) -> bool {
    block.statements.iter().any(stmt_has_lambda)
}

fn block_has_unary(block: &new_java2rust::java_ir::Block, op: UnaryOp) -> bool {
    block.statements.iter().any(|stmt| stmt_has_unary(stmt, op))
}

fn stmt_has_unary(stmt: &Stmt, op: UnaryOp) -> bool {
    match stmt {
        Stmt::VarDecl {
            initializer: Some(expr),
            ..
        }
        | Stmt::Expr(expr)
        | Stmt::Return(Some(expr))
        | Stmt::Throw(expr) => expr_has_unary(expr, op),
        Stmt::Assign { target, value } => expr_has_unary(target, op) || expr_has_unary(value, op),
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            expr_has_unary(condition, op)
                || block_has_unary(then_block, op)
                || else_block
                    .as_ref()
                    .is_some_and(|block| block_has_unary(block, op))
        }
        Stmt::While {
            condition, body, ..
        } => expr_has_unary(condition, op) || block_has_unary(body, op),
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            init.iter().any(|stmt| stmt_has_unary(stmt, op))
                || condition
                    .as_ref()
                    .is_some_and(|expr| expr_has_unary(expr, op))
                || update.iter().any(|expr| expr_has_unary(expr, op))
                || block_has_unary(body, op)
        }
        Stmt::EnhancedFor { iterable, body, .. } => {
            expr_has_unary(iterable, op) || block_has_unary(body, op)
        }
        Stmt::Switch { selector, cases } => {
            expr_has_unary(selector, op)
                || cases
                    .iter()
                    .any(|case| case.statements.iter().any(|stmt| stmt_has_unary(stmt, op)))
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            resources
                .iter()
                .any(|resource| stmt_has_unary(resource, op))
                || block_has_unary(body, op)
                || catches.iter().any(|catch| block_has_unary(&catch.body, op))
                || finally_block
                    .as_ref()
                    .is_some_and(|block| block_has_unary(block, op))
        }
        Stmt::LocalType(ty) => ty.members.iter().any(|member| match member {
            Member::Method(method) => method
                .body
                .as_ref()
                .is_some_and(|body| block_has_unary(body, op)),
            _ => false,
        }),
        Stmt::ConstructorInvocation { args, .. } => {
            args.iter().any(|expr| expr_has_unary(expr, op))
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => block_has_unary(block, op),
        _ => false,
    }
}

fn expr_has_unary(expr: &Expr, op: UnaryOp) -> bool {
    match expr {
        Expr::Unary { op: actual, expr } => *actual == op || expr_has_unary(expr, op),
        Expr::FieldAccess(receiver, _, _) => expr_has_unary(receiver, op),
        Expr::ArrayAccess(array, index) => expr_has_unary(array, op) || expr_has_unary(index, op),
        Expr::Binary { left, right, .. } => expr_has_unary(left, op) || expr_has_unary(right, op),
        Expr::Cast { expr, .. } | Expr::InstanceOf { expr, .. } => expr_has_unary(expr, op),
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            expr_has_unary(condition, op)
                || expr_has_unary(then_expr, op)
                || expr_has_unary(else_expr, op)
        }
        Expr::Call { receiver, args, .. } => {
            receiver
                .as_ref()
                .is_some_and(|expr| expr_has_unary(expr, op))
                || args.iter().any(|expr| expr_has_unary(expr, op))
        }
        Expr::New { args, .. } => args.iter().any(|expr| expr_has_unary(expr, op)),
        Expr::Lambda { body, .. } => match body {
            new_java2rust::java_ir::LambdaBody::Expr(expr) => expr_has_unary(expr, op),
            new_java2rust::java_ir::LambdaBody::Block(block) => block_has_unary(block, op),
        },
        _ => false,
    }
}

fn stmt_has_lambda(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::VarDecl {
            initializer: Some(expr),
            ..
        }
        | Stmt::Expr(expr)
        | Stmt::Return(Some(expr))
        | Stmt::Throw(expr) => expr_has_lambda(expr),
        Stmt::Assign { target, value } => expr_has_lambda(target) || expr_has_lambda(value),
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            expr_has_lambda(condition)
                || block_has_lambda(then_block)
                || else_block.as_ref().is_some_and(block_has_lambda)
        }
        Stmt::While {
            condition, body, ..
        } => expr_has_lambda(condition) || block_has_lambda(body),
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            init.iter().any(stmt_has_lambda)
                || condition.as_ref().is_some_and(expr_has_lambda)
                || update.iter().any(expr_has_lambda)
                || block_has_lambda(body)
        }
        Stmt::EnhancedFor { iterable, body, .. } => {
            expr_has_lambda(iterable) || block_has_lambda(body)
        }
        Stmt::Switch { selector, cases } => {
            expr_has_lambda(selector)
                || cases
                    .iter()
                    .any(|case| case.statements.iter().any(stmt_has_lambda))
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            resources.iter().any(stmt_has_lambda)
                || block_has_lambda(body)
                || catches.iter().any(|catch| block_has_lambda(&catch.body))
                || finally_block.as_ref().is_some_and(block_has_lambda)
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => block_has_lambda(block),
        _ => false,
    }
}

fn expr_has_lambda(expr: &Expr) -> bool {
    match expr {
        Expr::Lambda { .. } => true,
        Expr::FieldAccess(receiver, _, _) => expr_has_lambda(receiver),
        Expr::ArrayAccess(array, index) => expr_has_lambda(array) || expr_has_lambda(index),
        Expr::Binary { left, right, .. } => expr_has_lambda(left) || expr_has_lambda(right),
        Expr::Unary { expr, .. } | Expr::Cast { expr, .. } | Expr::InstanceOf { expr, .. } => {
            expr_has_lambda(expr)
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => expr_has_lambda(condition) || expr_has_lambda(then_expr) || expr_has_lambda(else_expr),
        Expr::Call { receiver, args, .. } => {
            receiver.as_ref().is_some_and(|expr| expr_has_lambda(expr))
                || args.iter().any(expr_has_lambda)
        }
        Expr::New { args, .. } => args.iter().any(expr_has_lambda),
        _ => false,
    }
}
