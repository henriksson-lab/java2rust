//! Finite public/protected JDK member-TYPE namespace inventory.
//! Naming only: no generic substitutions, storage, constructor or header ABI.
//! Audited on OpenJDK 19.0.2; JVM metadata queried twice with identical bytes.
//! Evidence: formatter-index-dd0-entry/r18-jdk-member-inventory/results.json.
//! Same-package package-private visibility deliberately remains Pending.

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
        "java.nio.channels.ClosedChannelException" => "java.nio.channels",
        "java.nio.file.AccessDeniedException" => "java.nio.file",
        "java.nio.file.FileAlreadyExistsException" => "java.nio.file",
        "java.nio.file.FileSystemException" => "java.nio.file",
        "java.nio.file.NoSuchFileException" => "java.nio.file",
        "java.util.AbstractCollection" => "java.util",
        "java.util.AbstractList" => "java.util",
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
        | "java.nio.channels.ClosedChannelException"
        | "java.nio.file.AccessDeniedException"
        | "java.nio.file.FileAlreadyExistsException"
        | "java.nio.file.FileSystemException"
        | "java.nio.file.NoSuchFileException"
        | "java.util.AbstractCollection"
        | "java.util.AbstractList"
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
