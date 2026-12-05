//! Finite public/protected JDK member-TYPE namespace inventory.
//! Naming only: no generic substitutions, storage, constructor or header ABI.
//! Audited on OpenJDK 19.0.2; JVM metadata queried twice with identical bytes.
//! Evidence: formatter-index-dd0-entry/r18-jdk-member-inventory/results.json.
//! Same-package package-private visibility deliberately remains Pending.
//! FileFilter/FilenameFilter/PathMatcher/FileVisitor extension: guarded
//! OpenJDK 19.0.2 queries in java2rust-a166-io-jdk-member-inventory, twice byteexact.
//! ParseException extension: original JDK19 reflection repeated byte-exactly;
//! evidence: tests/fixtures/parse_exception_member_types/PROVENANCE.json.
//! ThreadFactory/InvocationHandler extension: guarded OpenJDK 19.0.2 queries
//! in java2rust-a164-jdk-member-inventory/metadata-results.json, twice byteexact.

pub(super) fn inherited_types(
    owner: &str,
    requester_package: Option<&str>,
) -> Option<&'static [(&'static str, &'static str)]> {
    let package = match owner {
        "java.io.BufferedReader" => "java.io",
        "java.io.BufferedWriter" => "java.io",
        "java.io.ByteArrayInputStream" => "java.io",
        "java.io.ByteArrayOutputStream" => "java.io",
        "java.io.CharConversionException" => "java.io",
        "java.io.Closeable" => "java.io",
        "java.io.EOFException" => "java.io",
        "java.io.FileFilter" => "java.io",
        "java.io.FilenameFilter" => "java.io",
        "java.io.FileNotFoundException" => "java.io",
        "java.io.FilterInputStream" => "java.io",
        "java.io.FilterOutputStream" => "java.io",
        "java.io.FilterReader" => "java.io",
        "java.io.FilterWriter" => "java.io",
        "java.io.Flushable" => "java.io",
        "java.io.IOException" => "java.io",
        "java.io.InputStream" => "java.io",
        "java.io.InterruptedIOException" => "java.io",
        "java.io.InvalidClassException" => "java.io",
        "java.io.InvalidObjectException" => "java.io",
        "java.io.NotSerializableException" => "java.io",
        "java.io.ObjectInputStream" => "java.io",
        "java.io.ObjectOutputStream" => "java.io",
        "java.io.ObjectStreamException" => "java.io",
        "java.io.OptionalDataException" => "java.io",
        "java.io.OutputStream" => "java.io",
        "java.io.Reader" => "java.io",
        "java.io.Serializable" => "java.io",
        "java.io.StreamCorruptedException" => "java.io",
        "java.io.StringReader" => "java.io",
        "java.io.StringWriter" => "java.io",
        "java.io.SyncFailedException" => "java.io",
        "java.io.UTFDataFormatException" => "java.io",
        "java.io.UncheckedIOException" => "java.io",
        "java.io.UnsupportedEncodingException" => "java.io",
        "java.io.WriteAbortedException" => "java.io",
        "java.io.Writer" => "java.io",
        "java.lang.Appendable" => "java.lang",
        "java.lang.ArithmeticException" => "java.lang",
        "java.lang.ArrayIndexOutOfBoundsException" => "java.lang",
        "java.lang.ArrayStoreException" => "java.lang",
        "java.lang.AssertionError" => "java.lang",
        "java.lang.AutoCloseable" => "java.lang",
        "java.lang.CharSequence" => "java.lang",
        "java.lang.ClassCastException" => "java.lang",
        "java.lang.ClassNotFoundException" => "java.lang",
        "java.lang.Cloneable" => "java.lang",
        "java.lang.Comparable" => "java.lang",
        "java.lang.Enum" => "java.lang",
        "java.lang.Error" => "java.lang",
        "java.lang.Exception" => "java.lang",
        "java.lang.IllegalArgumentException" => "java.lang",
        "java.lang.IllegalMonitorStateException" => "java.lang",
        "java.lang.IllegalStateException" => "java.lang",
        "java.lang.IndexOutOfBoundsException" => "java.lang",
        "java.lang.InterruptedException" => "java.lang",
        "java.lang.Iterable" => "java.lang",
        "java.lang.NegativeArraySizeException" => "java.lang",
        "java.lang.NullPointerException" => "java.lang",
        "java.lang.Number" => "java.lang",
        "java.lang.NumberFormatException" => "java.lang",
        "java.lang.Object" => "java.lang",
        "java.lang.OutOfMemoryError" => "java.lang",
        "java.lang.Readable" => "java.lang",
        "java.lang.Record" => "java.lang",
        "java.lang.Runnable" => "java.lang",
        "java.lang.RuntimeException" => "java.lang",
        "java.lang.StackOverflowError" => "java.lang",
        "java.lang.StringIndexOutOfBoundsException" => "java.lang",
        "java.lang.Throwable" => "java.lang",
        "java.lang.UnsupportedOperationException" => "java.lang",
        "java.lang.reflect.InvocationHandler" => "java.lang.reflect",
        "java.net.BindException" => "java.net",
        "java.net.ConnectException" => "java.net",
        "java.net.MalformedURLException" => "java.net",
        "java.net.NoRouteToHostException" => "java.net",
        "java.net.ProtocolException" => "java.net",
        "java.net.SocketException" => "java.net",
        "java.net.SocketTimeoutException" => "java.net",
        "java.net.UnknownHostException" => "java.net",
        "java.net.UnknownServiceException" => "java.net",
        "java.nio.BufferOverflowException" => "java.nio",
        "java.nio.BufferUnderflowException" => "java.nio",
        "java.nio.ReadOnlyBufferException" => "java.nio",
        "java.nio.charset.IllegalCharsetNameException" => "java.nio.charset",
        "java.nio.charset.UnsupportedCharsetException" => "java.nio.charset",
        "java.nio.channels.ClosedChannelException" => "java.nio.channels",
        "java.nio.file.AccessDeniedException" => "java.nio.file",
        "java.nio.file.FileAlreadyExistsException" => "java.nio.file",
        "java.nio.file.FileVisitor" => "java.nio.file",
        "java.nio.file.FileSystemException" => "java.nio.file",
        "java.nio.file.PathMatcher" => "java.nio.file",
        "java.nio.file.NoSuchFileException" => "java.nio.file",
        "java.text.ParseException" => "java.text",
        "java.util.AbstractCollection" => "java.util",
        "java.util.AbstractList" => "java.util",
        "java.util.ArrayList" => "java.util",
        "java.util.AbstractMap" => "java.util",
        "java.util.AbstractSequentialList" => "java.util",
        "java.util.AbstractSet" => "java.util",
        "java.util.Collection" => "java.util",
        "java.util.Comparator" => "java.util",
        "java.util.ConcurrentModificationException" => "java.util",
        "java.util.Deque" => "java.util",
        "java.util.IllegalFormatArgumentIndexException" => "java.util",
        "java.util.IllegalFormatException" => "java.util",
        "java.util.InputMismatchException" => "java.util",
        "java.util.Iterator" => "java.util",
        "java.util.List" => "java.util",
        "java.util.ListIterator" => "java.util",
        "java.util.Map" => "java.util",
        "java.util.Map.Entry" => "java.util",
        "java.util.MissingFormatArgumentException" => "java.util",
        "java.util.NavigableMap" => "java.util",
        "java.util.NavigableSet" => "java.util",
        "java.util.NoSuchElementException" => "java.util",
        "java.util.Queue" => "java.util",
        "java.util.Set" => "java.util",
        "java.util.SortedMap" => "java.util",
        "java.util.SortedSet" => "java.util",
        "java.util.Spliterator" => "java.util",
        "java.util.Spliterator.OfDouble" => "java.util",
        "java.util.Spliterator.OfInt" => "java.util",
        "java.util.Spliterator.OfLong" => "java.util",
        "java.util.Spliterator.OfPrimitive" => "java.util",
        "java.util.concurrent.ExecutionException" => "java.util.concurrent",
        "java.util.concurrent.ThreadFactory" => "java.util.concurrent",
        "java.util.concurrent.atomic.AtomicInteger" => "java.util.concurrent.atomic",
        "java.util.concurrent.atomic.AtomicLong" => "java.util.concurrent.atomic",
        "java.util.concurrent.atomic.AtomicReference" => "java.util.concurrent.atomic",
        "java.util.function.BiConsumer" => "java.util.function",
        "java.util.function.BiFunction" => "java.util.function",
        "java.util.function.BiPredicate" => "java.util.function",
        "java.util.function.BinaryOperator" => "java.util.function",
        "java.util.function.BooleanSupplier" => "java.util.function",
        "java.util.function.Consumer" => "java.util.function",
        "java.util.function.DoubleConsumer" => "java.util.function",
        "java.util.function.DoubleFunction" => "java.util.function",
        "java.util.function.DoubleSupplier" => "java.util.function",
        "java.util.function.Function" => "java.util.function",
        "java.util.function.IntConsumer" => "java.util.function",
        "java.util.function.IntFunction" => "java.util.function",
        "java.util.function.IntSupplier" => "java.util.function",
        "java.util.function.LongConsumer" => "java.util.function",
        "java.util.function.LongFunction" => "java.util.function",
        "java.util.function.LongSupplier" => "java.util.function",
        "java.util.function.Predicate" => "java.util.function",
        "java.util.function.Supplier" => "java.util.function",
        "java.util.function.ToDoubleFunction" => "java.util.function",
        "java.util.function.ToIntFunction" => "java.util.function",
        "java.util.function.ToLongFunction" => "java.util.function",
        "java.util.function.UnaryOperator" => "java.util.function",
        "java.util.jar.JarException" => "java.util.jar",
        "java.util.regex.PatternSyntaxException" => "java.util.regex",
        "java.util.zip.ZipException" => "java.util.zip",
        _ => return None,
    };
    if requester_package == Some(package) {
        return None;
    }
    Some(match owner {
        "java.io.ObjectInputStream" => &[("GetField", "java.io.ObjectInputStream.GetField")],
        "java.io.ObjectOutputStream" => &[("PutField", "java.io.ObjectOutputStream.PutField")],
        "java.lang.Enum" => &[("EnumDesc", "java.lang.Enum.EnumDesc")],
        "java.util.AbstractMap" => &[
            ("Entry", "java.util.Map.Entry"),
            ("SimpleEntry", "java.util.AbstractMap.SimpleEntry"),
            (
                "SimpleImmutableEntry",
                "java.util.AbstractMap.SimpleImmutableEntry",
            ),
        ],
        "java.util.Map" => &[("Entry", "java.util.Map.Entry")],
        "java.util.NavigableMap" => &[("Entry", "java.util.Map.Entry")],
        "java.util.SortedMap" => &[("Entry", "java.util.Map.Entry")],
        "java.util.Spliterator" => &[
            ("OfDouble", "java.util.Spliterator.OfDouble"),
            ("OfInt", "java.util.Spliterator.OfInt"),
            ("OfLong", "java.util.Spliterator.OfLong"),
            ("OfPrimitive", "java.util.Spliterator.OfPrimitive"),
        ],
        "java.util.Spliterator.OfDouble" => &[
            ("OfDouble", "java.util.Spliterator.OfDouble"),
            ("OfInt", "java.util.Spliterator.OfInt"),
            ("OfLong", "java.util.Spliterator.OfLong"),
            ("OfPrimitive", "java.util.Spliterator.OfPrimitive"),
        ],
        "java.util.Spliterator.OfInt" => &[
            ("OfDouble", "java.util.Spliterator.OfDouble"),
            ("OfInt", "java.util.Spliterator.OfInt"),
            ("OfLong", "java.util.Spliterator.OfLong"),
            ("OfPrimitive", "java.util.Spliterator.OfPrimitive"),
        ],
        "java.util.Spliterator.OfLong" => &[
            ("OfDouble", "java.util.Spliterator.OfDouble"),
            ("OfInt", "java.util.Spliterator.OfInt"),
            ("OfLong", "java.util.Spliterator.OfLong"),
            ("OfPrimitive", "java.util.Spliterator.OfPrimitive"),
        ],
        "java.util.Spliterator.OfPrimitive" => &[
            ("OfDouble", "java.util.Spliterator.OfDouble"),
            ("OfInt", "java.util.Spliterator.OfInt"),
            ("OfLong", "java.util.Spliterator.OfLong"),
            ("OfPrimitive", "java.util.Spliterator.OfPrimitive"),
        ],
        "java.io.BufferedReader"
        | "java.io.BufferedWriter"
        | "java.io.ByteArrayInputStream"
        | "java.io.ByteArrayOutputStream"
        | "java.io.CharConversionException"
        | "java.io.Closeable"
        | "java.io.EOFException"
        | "java.io.FileFilter"
        | "java.io.FilenameFilter"
        | "java.io.FileNotFoundException"
        | "java.io.FilterInputStream"
        | "java.io.FilterOutputStream"
        | "java.io.FilterReader"
        | "java.io.FilterWriter"
        | "java.io.Flushable"
        | "java.io.IOException"
        | "java.io.InputStream"
        | "java.io.InterruptedIOException"
        | "java.io.InvalidClassException"
        | "java.io.InvalidObjectException"
        | "java.io.NotSerializableException"
        | "java.io.ObjectStreamException"
        | "java.io.OptionalDataException"
        | "java.io.OutputStream"
        | "java.io.Reader"
        | "java.io.Serializable"
        | "java.io.StreamCorruptedException"
        | "java.io.StringReader"
        | "java.io.StringWriter"
        | "java.io.SyncFailedException"
        | "java.io.UTFDataFormatException"
        | "java.io.UncheckedIOException"
        | "java.io.UnsupportedEncodingException"
        | "java.io.WriteAbortedException"
        | "java.io.Writer"
        | "java.lang.Appendable"
        | "java.lang.ArithmeticException"
        | "java.lang.ArrayIndexOutOfBoundsException"
        | "java.lang.ArrayStoreException"
        | "java.lang.AssertionError"
        | "java.lang.AutoCloseable"
        | "java.lang.CharSequence"
        | "java.lang.ClassCastException"
        | "java.lang.ClassNotFoundException"
        | "java.lang.Cloneable"
        | "java.lang.Comparable"
        | "java.lang.Error"
        | "java.lang.Exception"
        | "java.lang.IllegalArgumentException"
        | "java.lang.IllegalMonitorStateException"
        | "java.lang.IllegalStateException"
        | "java.lang.IndexOutOfBoundsException"
        | "java.lang.InterruptedException"
        | "java.lang.Iterable"
        | "java.lang.NegativeArraySizeException"
        | "java.lang.NullPointerException"
        | "java.lang.Number"
        | "java.lang.NumberFormatException"
        | "java.lang.Object"
        | "java.lang.OutOfMemoryError"
        | "java.lang.Readable"
        | "java.lang.Record"
        | "java.lang.Runnable"
        | "java.lang.RuntimeException"
        | "java.lang.StackOverflowError"
        | "java.lang.StringIndexOutOfBoundsException"
        | "java.lang.Throwable"
        | "java.lang.UnsupportedOperationException"
        | "java.lang.reflect.InvocationHandler"
        | "java.net.BindException"
        | "java.net.ConnectException"
        | "java.net.MalformedURLException"
        | "java.net.NoRouteToHostException"
        | "java.net.ProtocolException"
        | "java.net.SocketException"
        | "java.net.SocketTimeoutException"
        | "java.net.UnknownHostException"
        | "java.net.UnknownServiceException"
        | "java.nio.BufferOverflowException"
        | "java.nio.BufferUnderflowException"
        | "java.nio.ReadOnlyBufferException"
        | "java.nio.charset.IllegalCharsetNameException"
        | "java.nio.charset.UnsupportedCharsetException"
        | "java.nio.channels.ClosedChannelException"
        | "java.nio.file.AccessDeniedException"
        | "java.nio.file.FileAlreadyExistsException"
        | "java.nio.file.FileVisitor"
        | "java.nio.file.FileSystemException"
        | "java.nio.file.PathMatcher"
        | "java.nio.file.NoSuchFileException"
        | "java.text.ParseException"
        | "java.util.AbstractCollection"
        | "java.util.AbstractList"
        | "java.util.ArrayList"
        | "java.util.AbstractSequentialList"
        | "java.util.AbstractSet"
        | "java.util.Collection"
        | "java.util.Comparator"
        | "java.util.ConcurrentModificationException"
        | "java.util.Deque"
        | "java.util.IllegalFormatArgumentIndexException"
        | "java.util.IllegalFormatException"
        | "java.util.InputMismatchException"
        | "java.util.Iterator"
        | "java.util.List"
        | "java.util.ListIterator"
        | "java.util.Map.Entry"
        | "java.util.MissingFormatArgumentException"
        | "java.util.NavigableSet"
        | "java.util.NoSuchElementException"
        | "java.util.Queue"
        | "java.util.Set"
        | "java.util.SortedSet"
        | "java.util.concurrent.ExecutionException"
        | "java.util.concurrent.ThreadFactory"
        | "java.util.concurrent.atomic.AtomicInteger"
        | "java.util.concurrent.atomic.AtomicLong"
        | "java.util.concurrent.atomic.AtomicReference"
        | "java.util.function.BiConsumer"
        | "java.util.function.BiFunction"
        | "java.util.function.BiPredicate"
        | "java.util.function.BinaryOperator"
        | "java.util.function.BooleanSupplier"
        | "java.util.function.Consumer"
        | "java.util.function.DoubleConsumer"
        | "java.util.function.DoubleFunction"
        | "java.util.function.DoubleSupplier"
        | "java.util.function.Function"
        | "java.util.function.IntConsumer"
        | "java.util.function.IntFunction"
        | "java.util.function.IntSupplier"
        | "java.util.function.LongConsumer"
        | "java.util.function.LongFunction"
        | "java.util.function.LongSupplier"
        | "java.util.function.Predicate"
        | "java.util.function.Supplier"
        | "java.util.function.ToDoubleFunction"
        | "java.util.function.ToIntFunction"
        | "java.util.function.ToLongFunction"
        | "java.util.function.UnaryOperator"
        | "java.util.jar.JarException"
        | "java.util.regex.PatternSyntaxException"
        | "java.util.zip.ZipException" => &[],
        _ => return None,
    })
}

pub(super) fn implicit_java_lang_owner(name: &str) -> Option<&'static str> {
    Some(match name {
        "Appendable" => "java.lang.Appendable",
        "ArithmeticException" => "java.lang.ArithmeticException",
        "ArrayIndexOutOfBoundsException" => "java.lang.ArrayIndexOutOfBoundsException",
        "ArrayStoreException" => "java.lang.ArrayStoreException",
        "AssertionError" => "java.lang.AssertionError",
        "AutoCloseable" => "java.lang.AutoCloseable",
        "CharSequence" => "java.lang.CharSequence",
        "ClassCastException" => "java.lang.ClassCastException",
        "ClassNotFoundException" => "java.lang.ClassNotFoundException",
        "Cloneable" => "java.lang.Cloneable",
        "Comparable" => "java.lang.Comparable",
        "Enum" => "java.lang.Enum",
        "Error" => "java.lang.Error",
        "Exception" => "java.lang.Exception",
        "IllegalArgumentException" => "java.lang.IllegalArgumentException",
        "IllegalMonitorStateException" => "java.lang.IllegalMonitorStateException",
        "IllegalStateException" => "java.lang.IllegalStateException",
        "IndexOutOfBoundsException" => "java.lang.IndexOutOfBoundsException",
        "InterruptedException" => "java.lang.InterruptedException",
        "Iterable" => "java.lang.Iterable",
        "NegativeArraySizeException" => "java.lang.NegativeArraySizeException",
        "NullPointerException" => "java.lang.NullPointerException",
        "Number" => "java.lang.Number",
        "NumberFormatException" => "java.lang.NumberFormatException",
        "Object" => "java.lang.Object",
        "OutOfMemoryError" => "java.lang.OutOfMemoryError",
        "Readable" => "java.lang.Readable",
        "Record" => "java.lang.Record",
        "Runnable" => "java.lang.Runnable",
        "RuntimeException" => "java.lang.RuntimeException",
        "StackOverflowError" => "java.lang.StackOverflowError",
        "StringIndexOutOfBoundsException" => "java.lang.StringIndexOutOfBoundsException",
        "Throwable" => "java.lang.Throwable",
        "UnsupportedOperationException" => "java.lang.UnsupportedOperationException",
        _ => return None,
    })
}


#[cfg(test)]
mod audited_empty_member_type_binding_contracts {
    use crate::java_ir::{Expr, JavaType, Member, MethodDecl, Program, Stmt, TypeDecl};

    fn bind(source: &str) -> (Program, Vec<String>) {
        let mut parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let pending = crate::original_string_type_binding::bind_raw_units(
            &mut [(&mut parsed.program, source)],
        );
        (parsed.program, pending)
    }
    fn host(program: &Program) -> &TypeDecl {
        program.types.iter().find(|ty| ty.name == "Host").expect("source Host")
    }
    fn method<'a>(program: &'a Program, name: &str) -> &'a MethodDecl {
        host(program).members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == name => Some(method),
            _ => None,
        }).expect("source method")
    }
    fn returned_birth(program: &Program) -> &JavaType {
        let method = method(program, "make");
        let Stmt::Return(Some(Expr::New { ty, .. })) =
            &method.body.as_ref().expect("body").statements[0]
        else { panic!("source constructor expression") };
        ty
    }
    fn nominal(name: &str) -> JavaType {
        JavaType::Named { name: name.into(), args: vec![] }
    }

    #[test]
    fn audited_thread_factory_string_qualifier_binds_original_scope() {
        let (program, pending) = bind(r#"
            import java.util.concurrent.ThreadFactory;
            abstract class Host implements ThreadFactory {
                String text() { return String.format("%d", 7); }
            }
        "#);
        assert!(pending.is_empty(), "{pending:?}");
        let text = method(&program, "text");
        assert_eq!(text.return_type, JavaType::String);
        let Stmt::Return(Some(Expr::Call { receiver: Some(receiver), name, .. })) =
            &text.body.as_ref().unwrap().statements[0]
        else { panic!("original static qualifier call") };
        assert_eq!(receiver.as_ref(), &Expr::Var("String".into(), Default::default()));
        assert_eq!(name, "format");
    }

    #[test]
    fn audited_invocation_handler_hash_set_birth_binds_original_scope() {
        let (program, pending) = bind(r#"
            import java.lang.reflect.InvocationHandler;
            import java.util.HashSet;
            abstract class Host implements InvocationHandler {
                Object make() { return new HashSet<String>(); }
            }
        "#);
        assert!(pending.is_empty(), "{pending:?}");
        assert_eq!(returned_birth(&program), &JavaType::Named {
            name: "java.util.HashSet".into(), args: vec![JavaType::String],
        });
    }

    #[test]
    fn audited_empty_jdk_scope_preserves_source_inherited_string() {
        let (program, pending) = bind(r#"
            import java.util.concurrent.ThreadFactory;
            class Base { public static class String {} }
            abstract class Host extends Base implements ThreadFactory {
                String selected;
            }
        "#);
        assert!(pending.is_empty(), "{pending:?}");
        let field = host(&program).members.iter().find_map(|member| match member {
            Member::Field(field) if field.name == "selected" => Some(field), _ => None,
        }).unwrap();
        assert_eq!(field.ty, nominal("Base$String"));
    }

    #[test]
    fn audited_empty_jdk_scope_preserves_source_inherited_hash_set() {
        let (program, pending) = bind(r#"
            import java.lang.reflect.InvocationHandler;
            import java.util.HashSet;
            class Base { public static class HashSet {} }
            abstract class Host extends Base implements InvocationHandler {
                Object make() { return new HashSet(); }
            }
        "#);
        assert!(pending.is_empty(), "{pending:?}");
        assert_eq!(returned_birth(&program), &nominal("Base$HashSet"));
    }

    #[test]
    fn audited_owner_leaf_never_grants_inventory_to_source_interface() {
        let (program, pending) = bind(r#"
            interface ThreadFactory { class String {} }
            abstract class Host implements ThreadFactory { String selected; }
        "#);
        assert!(pending.is_empty(), "{pending:?}");
        let Member::Field(field) = &host(&program).members[0] else { panic!() };
        assert_eq!(field.ty, nominal("ThreadFactory$String"));
        let (program, pending) = bind(r#"
            interface InvocationHandler { class HashSet {} }
            abstract class Host implements InvocationHandler {
                Object make() { return new HashSet(); }
            }
        "#);
        assert!(pending.is_empty(), "{pending:?}");
        assert_eq!(returned_birth(&program), &nominal("InvocationHandler$HashSet"));
    }

    #[test]
    fn audited_inventory_unknown_parent_stays_pending() {
        for source in [
            "import foreign.Parent; class Host extends Parent { Object make(){return String.valueOf(1);} }",
            "import foreign.Parent; import java.util.HashSet; class Host extends Parent { Object make(){return new HashSet();} }",
        ] {
            let (_, pending) = bind(source);
            assert!(!pending.is_empty(), "unknown inherited namespace: {source}");
        }
        assert_eq!(super::inherited_types("foreign.ThreadFactory", None), None);
        assert_eq!(super::inherited_types("foreign.InvocationHandler", None), None);
    }

    #[test]
    fn audited_inventory_same_package_remains_pending() {
        for (owner, package) in [
            ("java.util.concurrent.ThreadFactory", "java.util.concurrent"),
            ("java.lang.reflect.InvocationHandler", "java.lang.reflect"),
        ] {
            assert_eq!(super::inherited_types(owner, Some(package)), None);
            assert_eq!(super::inherited_types(owner, Some("client")), Some(&[][..]));
        }
        for source in [
            "package java.util.concurrent; import java.util.concurrent.ThreadFactory; abstract class Host implements ThreadFactory { Object make(){return String.valueOf(1);} }",
            "package java.lang.reflect; import java.lang.reflect.InvocationHandler; import java.util.HashSet; abstract class Host implements InvocationHandler { Object make(){return new HashSet();} }",
        ] {
            let (_, pending) = bind(source);
            assert!(!pending.is_empty(), "same-package visibility remains unknown: {source}");
        }
    }
}


#[cfg(test)]
mod audited_io_member_type_binding_contracts {
    use crate::java_ir::{Expr, JavaType, Member, Program, Stmt};

    const OWNERS: [(&str, &str); 4] = [
        ("java.io.FileFilter", "java.io"),
        ("java.io.FilenameFilter", "java.io"),
        ("java.nio.file.PathMatcher", "java.nio.file"),
        ("java.nio.file.FileVisitor", "java.nio.file"),
    ];
    fn bind(source: &str) -> (Program, Vec<String>) {
        let mut parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let pending = crate::original_string_type_binding::bind_raw_units(
            &mut [(&mut parsed.program, source)],
        );
        (parsed.program, pending)
    }
    fn returned<'a>(program: &'a Program, name: &str) -> &'a Expr {
        let host = program.types.iter().find(|ty| ty.name == "Host").unwrap();
        let method = host.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == name => Some(method), _ => None,
        }).unwrap();
        let Stmt::Return(Some(value)) = &method.body.as_ref().unwrap().statements[0]
        else { panic!("source return") };
        value
    }
    fn nominal(name: &str) -> JavaType {
        JavaType::Named { name: name.into(), args: vec![] }
    }
    fn composed_source(body: &str) -> String {
        format!(r#"
            import java.io.FileFilter;
            import java.io.FilenameFilter;
            import java.nio.file.PathMatcher;
            import java.nio.file.FileVisitor;
            interface SourceFilter extends FileFilter, FilenameFilter, PathMatcher {{}}
            interface SourceVisitor extends FileVisitor<java.nio.file.Path> {{}}
            abstract class Base implements SourceFilter, SourceVisitor {{}}
            abstract class Host extends Base implements java.io.Serializable {{ {body} }}
        "#)
    }

    #[test]
    fn audited_io_each_interface_preserves_string_array_type_scope() {
        for (owner, _) in OWNERS {
            let source = format!("abstract class Host implements {owner} {{ String[] make() {{ return new String[] {{\"x\"}}; }} }}");
            let (program, pending) = bind(&source);
            assert!(pending.is_empty(), "{owner}: {pending:?}");
            let Expr::ArrayCreation { element_type, .. } = returned(&program, "make")
            else { panic!("source array creation") };
            assert_eq!(element_type, &JavaType::String);
        }
    }

    #[test]
    fn audited_io_transitive_source_parents_bind_string_constructor() {
        let source = composed_source("String make(byte[] bytes) { return new String(bytes, java.nio.charset.StandardCharsets.UTF_8); }");
        let (program, pending) = bind(&source);
        assert!(pending.is_empty(), "{pending:?}");
        let Expr::New { ty, args, .. } = returned(&program, "make")
        else { panic!("source String constructor") };
        assert_eq!(ty, &JavaType::String);
        assert_eq!(args.len(), 2);
    }

    #[test]
    fn audited_io_transitive_source_parents_bind_string_array() {
        let source = composed_source("String[] make(String value) { return new String[] {value}; }");
        let (program, pending) = bind(&source);
        assert!(pending.is_empty(), "{pending:?}");
        let Expr::ArrayCreation { element_type, initializer: Some(values), .. } = returned(&program, "make")
        else { panic!("source String array") };
        assert_eq!(element_type, &JavaType::String);
        assert_eq!(values, &vec![Expr::Var("value".into(), Default::default())]);
    }

    #[test]
    fn audited_io_transitive_source_parents_bind_intersection_cast_string_child() {
        let source = composed_source("Object make() { return (java.util.function.Function<java.nio.file.Path, String> & java.io.Serializable) java.nio.file.Path::toString; }");
        let (program, pending) = bind(&source);
        assert!(pending.is_empty(), "{pending:?}");
        let Expr::Cast { ty, expr, .. } = returned(&program, "make")
        else { panic!("original intersection cast") };
        assert_eq!(ty, &JavaType::Intersection(vec![JavaType::Named {
            name: "java.util.function.Function".into(),
            args: vec![nominal("java.nio.file.Path"), JavaType::String],
        }, nominal("java.io.Serializable")]));
        assert!(matches!(expr.as_ref(), Expr::MethodReference { method, .. } if method == "toString"));
    }

    #[test]
    fn audited_io_source_member_string_keeps_precedence_over_empty_inventory() {
        let source = r#"
            import java.io.FileFilter;
            import java.io.FilenameFilter;
            import java.nio.file.PathMatcher;
            import java.nio.file.FileVisitor;
            interface SourceFilter extends FileFilter, FilenameFilter, PathMatcher { class String {} }
            interface SourceVisitor extends FileVisitor<java.nio.file.Path> {}
            abstract class Base implements SourceFilter, SourceVisitor {}
            abstract class Host extends Base { String[] make(){return new String[] {};} }
        "#;
        let (program, pending) = bind(source);
        assert!(pending.is_empty(), "{pending:?}");
        let Expr::ArrayCreation { element_type, .. } = returned(&program, "make")
        else { panic!("source shadow array") };
        assert_eq!(element_type, &nominal("SourceFilter$String"));
    }

    #[test]
    fn audited_io_source_owner_leaf_never_receives_platform_inventory() {
        for leaf in ["FileFilter", "FilenameFilter", "PathMatcher", "FileVisitor"] {
            let source = format!("interface {leaf} {{ class String {{}} }} abstract class Host implements {leaf} {{ String[] make(){{return new String[] {{}};}} }}");
            let (program, pending) = bind(&source);
            assert!(pending.is_empty(), "{leaf}: {pending:?}");
            let Expr::ArrayCreation { element_type, .. } = returned(&program, "make")
            else { panic!("source interface shadow") };
            assert_eq!(element_type, &nominal(&format!("{leaf}$String")));
        }
    }

    #[test]
    fn audited_io_unknown_and_same_package_namespaces_stay_pending() {
        for (owner, package) in OWNERS {
            assert_eq!(super::inherited_types(owner, Some(package)), None);
            assert_eq!(super::inherited_types(owner, Some("client")), Some(&[][..]));
            assert_eq!(super::inherited_types(&format!("foreign.{}", owner.rsplit('.').next().unwrap()), None), None);
            let source = format!("package {package}; abstract class Host implements {owner} {{ String[] make(){{return new String[] {{}};}} }}");
            let (_, pending) = bind(&source);
            assert!(!pending.is_empty(), "same-package veto: {owner}");
        }
        let source = composed_source("String[] make(){return new String[] {};}").replace("implements SourceFilter, SourceVisitor", "implements SourceFilter, SourceVisitor, foreign.Unknown");
        let (_, pending) = bind(&source);
        assert!(!pending.is_empty(), "one known branch cannot erase unknown ancestors");
    }
}

#[cfg(test)]
mod audited_arraylist_member_type_contracts {
    use super::*;
    #[test]
    fn arraylist_external_member_type_closure_is_empty_and_exact() {
        // Guarded JDK19 reflection plus javap repeated byte-exactly:
        // .tmp/a685-jdk-arraylist-member-types/RESULT.json.
        assert_eq!(inherited_types("java.util.ArrayList", Some("client")), Some(&[][..]));
        assert!(inherited_types("java.util.ArrayList", Some("java.util")).is_none(), "package-private names remain unproved");
        assert!(inherited_types("ArrayList", Some("client")).is_none());
        assert!(inherited_types("q.ArrayList", Some("client")).is_none());
    }
    #[test]
    fn source_subclass_original_object_override_remains_selectable() {
        let parsed = crate::parser::parse_java_source("import java.util.*; class OwnList extends ArrayList<Object> {public boolean contains(Object query){return false;}} class InheritedQuery {boolean run(OwnList values,Object query){return values.contains(query);}}");
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        let owner = resolved.program.types.iter().find(|ty| ty.name == "InheritedQuery").unwrap();
        let method = owner.members.iter().find_map(|member| match member { crate::java_ir::Member::Method(method) if method.name == "run" => Some(method), _ => None }).unwrap();
        let crate::java_ir::Stmt::Return(Some(crate::java_ir::Expr::Call { resolved: Some(call), .. })) = &method.body.as_ref().unwrap().statements[0] else { panic!("actual selected SOURCE call"); };
        assert_eq!(call.declaring_type, "OwnList");
    }
    #[test]
    fn source_arraylist_member_object_is_not_replaced_by_platform_absence() {
        let source = "class ArrayList<T> { static class Object {} } class Host extends ArrayList<String> { Object make(){return null;} }";
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let parent = parsed.program.types.iter().find(|ty| ty.name == "ArrayList").unwrap();
        let original = parent.members.iter().find_map(|member| match member {
            crate::java_ir::Member::Type(child) if child.name == "Object" => child.original_declaration.clone(),
            _ => None,
        }).expect("authentic original SOURCE nested Object declaration");
        // The original String preparation cut does not qualify every Object
        // use. Inspect the full resolver's declaration identity, rather than
        // imposing a binary/canonical spelling on an earlier phase.
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        let parent = resolved.program.types.iter().find(|ty| ty.name == "ArrayList").unwrap();
        let selected = parent.members.iter().find_map(|member| match member {
            crate::java_ir::Member::Type(child) if child.original_declaration.as_ref() == Some(&original) => Some(child),
            _ => None,
        }).expect("same original SOURCE declaration after qualification");
        assert!(original.matches_type_declaration(selected));
        let host = resolved.program.types.iter().find(|ty| ty.name == "Host").unwrap();
        let method = host.members.iter().find_map(|member| match member { crate::java_ir::Member::Method(method) if method.name == "make" => Some(method), _ => None }).unwrap();
        assert!(matches!(&method.return_type, crate::java_ir::JavaType::Named { name, args }
            if name == &selected.name && args.is_empty()), "SOURCE selected owner {:?}, actual return {:?}", selected.name, method.return_type);
        assert_ne!(selected.name, "java.lang.Object");
    }
}

#[cfg(test)]
mod audited_text_parse_exception_member_type_contracts {
    use super::*;
    use crate::java_ir::{JavaType,Member};
    fn bind(source:&str)->(crate::java_ir::Program,Vec<String>){
        let mut parsed=crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
        let pending=crate::original_string_type_binding::bind_raw_units(&mut[(&mut parsed.program,source)]);
        (parsed.program,pending)
    }
    #[test]
    fn native_parse_exception_has_exact_empty_public_protected_member_type_closure(){
        // Original JDK19 reflection traversed ParseException, Exception,
        // Throwable, Object and Serializable; repeated output was byte-exact.
        // Repository oracle: tests/fixtures/parse_exception_member_types/.
        assert_eq!(inherited_types("java.text.ParseException",Some("org.apache.commons.cli")),Some(&[][..]));
        assert_eq!(inherited_types("java.text.ParseException",None),Some(&[][..]));
        for name in ["ParseException","foreign.ParseException"] {
            assert_eq!(inherited_types(name,None),None,"{name}");
        }
        assert_eq!(inherited_types("java.text.ParseException",Some("java.text")),None);
    }
    #[test]
    fn subclass_string_constructor_formal_uses_original_lexical_namespace(){
        let (program,pending)=bind("package org.apache.commons.cli; class NativeParseSubclass extends java.text.ParseException { NativeParseSubclass(String message,int offset){super(message,offset);} }");
        assert!(pending.is_empty(),"{pending:?}");
        let owner=program.types.iter().find(|owner|owner.name.ends_with("NativeParseSubclass")).unwrap();
        let ctor=owner.members.iter().find_map(|member|if let Member::Constructor(ctor)=member{Some(ctor)}else{None}).unwrap();
        assert_eq!(ctor.params[0].ty,JavaType::String);
    }
    #[test]
    fn source_shadow_and_unknown_or_same_package_ancestry_do_not_borrow_native_absence(){
        let (program,pending)=bind("class ParseException {static class String {}} class Host extends ParseException {Host(String message){}}");
        assert!(pending.is_empty(),"{pending:?}");
        let owner=program.types.iter().find(|owner|owner.name=="Host").unwrap();
        let ctor=owner.members.iter().find_map(|member|if let Member::Constructor(ctor)=member{Some(ctor)}else{None}).unwrap();
        assert!(matches!(&ctor.params[0].ty,JavaType::Named{name,..} if name.contains("String")),"{:?}",ctor.params[0].ty);
        assert_ne!(ctor.params[0].ty,JavaType::String);
        for source in [
            "class Host extends foreign.ParseException {Host(String message){}}",
            "package java.text; class Host extends java.text.ParseException {Host(String message){}}",
        ] {
            let (_,pending)=bind(source);assert!(!pending.is_empty(),"unknown inherited TYPE namespace must remain pending: {source}");
        }
    }
}

#[cfg(test)]
mod charset_exception_member_contracts {
    use super::*;

    #[test]
    fn charset_exception_member_types_require_exact_qualified_owner_and_visibility() {
        // JDK19 class-literal reflection: both immediate parents are
        // IllegalArgumentException; neither ancestry exposes public/protected
        // member classes. Same-package private visibility stays unproved.
        for owner in ["java.nio.charset.UnsupportedCharsetException", "java.nio.charset.IllegalCharsetNameException"] {
            assert_eq!(inherited_types(owner, Some("application")), Some(&[][..]));
            assert_eq!(inherited_types(owner, Some("java.nio.charset")), None);
            let short = owner.rsplit('.').next().unwrap();
            assert_eq!(inherited_types(short, Some("application")), None);
            assert_eq!(inherited_types(&format!("foreign.{short}"), Some("application")), None);
            assert_eq!(inherited_types(&format!("java.lang.{short}"), Some("application")), None);
        }
        assert_eq!(inherited_types("T", Some("application")), None);
    }
}
