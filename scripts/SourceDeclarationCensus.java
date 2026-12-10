import com.sun.source.tree.BlockTree;
import com.sun.source.tree.ClassTree;
import com.sun.source.tree.CompilationUnitTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.VariableTree;
import com.sun.source.util.JavacTask;
import com.sun.source.util.SourcePositions;
import com.sun.source.util.TreePath;
import com.sun.source.util.TreePathScanner;
import com.sun.source.util.Trees;
import java.nio.charset.StandardCharsets;
import java.nio.charset.Charset;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.HashSet;
import java.util.HexFormat;
import java.util.IdentityHashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import javax.lang.model.element.Element;
import javax.lang.model.element.ElementKind;
import javax.lang.model.element.ExecutableElement;
import javax.lang.model.element.Modifier;
import javax.lang.model.element.TypeElement;
import javax.lang.model.element.VariableElement;
import javax.lang.model.type.ArrayType;
import javax.lang.model.type.DeclaredType;
import javax.lang.model.type.TypeMirror;
import javax.lang.model.util.Elements;
import javax.lang.model.util.Types;
import javax.tools.Diagnostic;
import javax.tools.DiagnosticCollector;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileObject;
import javax.tools.StandardJavaFileManager;
import javax.tools.ToolProvider;

/** Independent metadata only: parse/analyze, never generate or execute input classes. */
public final class SourceDeclarationCensus {
    private final Path sourceRoot;
    private final Charset sourceEncoding;
    private final Trees trees;
    private final SourcePositions positions;
    private final Map<CompilationUnitTree, String> sourceTexts = new IdentityHashMap<>();
    private final Map<CompilationUnitTree, String> sourceHashes = new IdentityHashMap<>();
    private final Map<CompilationUnitTree, String> relativePaths = new IdentityHashMap<>();
    private Elements elements;
    private Types types;

    private SourceDeclarationCensus(Path sourceRoot, Charset sourceEncoding, JavacTask task) {
        this.sourceRoot = sourceRoot;
        this.sourceEncoding = sourceEncoding;
        trees = Trees.instance(task);
        positions = trees.getSourcePositions();
    }

    private static String sha256(byte[] bytes) throws Exception {
        return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(bytes));
    }

    private static Map<String, Object> object(Object... entries) {
        Map<String, Object> result = new LinkedHashMap<>();
        for (int index = 0; index < entries.length; index += 2) {
            result.put(entries[index].toString(), entries[index + 1]);
        }
        return result;
    }

    private static String quoteJson(String value) {
        StringBuilder result = new StringBuilder("\"");
        for (char character : value.toCharArray()) {
            switch (character) {
                case '"': result.append("\\\""); break;
                case '\\': result.append("\\\\"); break;
                case '\n': result.append("\\n"); break;
                case '\r': result.append("\\r"); break;
                case '\t': result.append("\\t"); break;
                default:
                    if (character < 32 || Character.isSurrogate(character)) {
                        result.append(String.format("\\u%04x", (int) character));
                    } else {
                        result.append(character);
                    }
            }
        }
        return result.append('"').toString();
    }

    private static String json(Object value) {
        if (value == null) return "null";
        if (value instanceof String text) return quoteJson(text);
        if (value instanceof Double number && !Double.isFinite(number)) {
            return json(object("nonfinite_java_constant", number.toString(),
                "raw_bits_hex", Long.toHexString(Double.doubleToRawLongBits(number))));
        }
        if (value instanceof Float number && !Float.isFinite(number)) {
            return json(object("nonfinite_java_constant", number.toString(),
                "raw_bits_hex", Integer.toHexString(Float.floatToRawIntBits(number))));
        }
        if (value instanceof Number || value instanceof Boolean) return value.toString();
        if (value instanceof Map<?, ?> map) {
            List<String> entries = new ArrayList<>();
            map.forEach((key, item) -> entries.add(quoteJson(key.toString()) + ":" + json(item)));
            return "{" + String.join(",", entries) + "}";
        }
        if (value instanceof Collection<?> collection) {
            List<String> entries = new ArrayList<>();
            for (Object item : collection) entries.add(json(item));
            return "[" + String.join(",", entries) + "]";
        }
        return quoteJson(value.toString());
    }

    private Map<String, Object> sourceSpan(CompilationUnitTree unit, Tree tree) throws Exception {
        if (tree == null) return null;
        long start = positions.getStartPosition(unit, tree);
        long end = positions.getEndPosition(unit, tree);
        String original = sourceTexts.get(unit);
        if (start < 0 || end < start || end > original.length()) {
            return object("valid", false, "start_utf16", start, "end_utf16", end);
        }
        return object("valid", true, "start_utf16", start, "end_utf16", end,
            "start_line", unit.getLineMap().getLineNumber(start),
            "start_column_utf16", unit.getLineMap().getColumnNumber(start),
            "sha256_utf8", sha256(original.substring((int) start, (int) end)
                .getBytes(StandardCharsets.UTF_8)));
    }

    /** Original parse membership and source slices must be frozen BEFORE analyze. */
    private final class Site {
        final CompilationUnitTree unit;
        final TreePath path;
        final Tree tree;
        final String kind;
        final int ordinal;
        final Map<String, Object> originalSpan;
        final Map<String, Object> bodySpan;
        final List<String> parseModifierFlags;
        final List<String> typeParameters;
        final String writtenType;

        Site(CompilationUnitTree unit, TreePath path, Tree tree, String kind,
             Tree bodyOrInitializer, int ordinal) {
            this.unit = unit;
            this.path = path;
            this.tree = tree;
            this.kind = kind;
            this.ordinal = ordinal;
            try {
                originalSpan = sourceSpan(unit, tree);
                bodySpan = sourceSpan(unit, bodyOrInitializer);
            } catch (Exception exception) {
                throw new IllegalStateException("Cannot freeze original source span", exception);
            }
            Set<Modifier> flags = Set.of();
            if (tree instanceof ClassTree declaration) flags = declaration.getModifiers().getFlags();
            if (tree instanceof MethodTree declaration) flags = declaration.getModifiers().getFlags();
            if (tree instanceof VariableTree declaration) flags = declaration.getModifiers().getFlags();
            parseModifierFlags = flags.stream().map(Object::toString).sorted().toList();
            typeParameters = tree instanceof ClassTree declaration
                ? declaration.getTypeParameters().stream().map(Object::toString).toList()
                : tree instanceof MethodTree declaration
                    ? declaration.getTypeParameters().stream().map(Object::toString).toList()
                    : List.of();
            writtenType = tree instanceof VariableTree declaration
                ? (declaration.getType() == null ? null : declaration.getType().toString())
                : tree instanceof MethodTree declaration
                    ? (declaration.getReturnType() == null ? null : declaration.getReturnType().toString())
                    : null;
        }
    }

    private Map<String, Object> readInput(CompilationUnitTree unit) throws Exception {
        Path source = Path.of(unit.getSourceFile().toUri()).toRealPath();
        byte[] bytes = Files.readAllBytes(source);
        String relativePath = sourceRoot.relativize(source).toString().replace('\\', '/');
        String hash = sha256(bytes);
        sourceTexts.put(unit, new String(bytes, sourceEncoding));
        sourceHashes.put(unit, hash);
        relativePaths.put(unit, relativePath);
        long topLevelCount = unit.getTypeDecls().stream().filter(tree -> tree instanceof ClassTree).count();
        return object("relative_path", relativePath, "sha256", hash,
            "package", unit.getPackageName() == null ? "" : unit.getPackageName().toString(),
            "package_info", source.getFileName().toString().equals("package-info.java"),
            "top_level_declaration_count", topLevelCount,
            "unit_disposition", topLevelCount == 0 ? "no_source_type_declarations" : "source_types_present");
    }

    private void freezeSites(CompilationUnitTree unit, List<Site> sites) {
        new TreePathScanner<Void, Void>() {
            int ordinal;

            private boolean directlyInType() {
                TreePath parent = getCurrentPath().getParentPath();
                return parent != null && parent.getLeaf() instanceof ClassTree;
            }

            @Override public Void visitClass(ClassTree tree, Void unused) {
                sites.add(new Site(unit, getCurrentPath(), tree, "type", null, ordinal++));
                return super.visitClass(tree, unused);
            }

            @Override public Void visitMethod(MethodTree tree, Void unused) {
                String kind = tree.getName().contentEquals("<init>") ? "constructor" : "method";
                sites.add(new Site(unit, getCurrentPath(), tree, kind, tree.getBody(), ordinal++));
                return super.visitMethod(tree, unused);
            }

            @Override public Void visitVariable(VariableTree tree, Void unused) {
                if (directlyInType()) {
                    sites.add(new Site(unit, getCurrentPath(), tree, "field", tree.getInitializer(), ordinal++));
                }
                return super.visitVariable(tree, unused);
            }

            @Override public Void visitBlock(BlockTree tree, Void unused) {
                if (directlyInType()) {
                    sites.add(new Site(unit, getCurrentPath(), tree,
                        tree.isStatic() ? "static_initializer" : "instance_initializer", tree, ordinal++));
                }
                return super.visitBlock(tree, unused);
            }
        }.scan(unit, null);
    }

    private String descriptor(TypeMirror type) {
        return switch (type.getKind()) {
            case BOOLEAN -> "Z";
            case BYTE -> "B";
            case SHORT -> "S";
            case INT -> "I";
            case LONG -> "J";
            case CHAR -> "C";
            case FLOAT -> "F";
            case DOUBLE -> "D";
            case VOID -> "V";
            case ARRAY -> "[" + descriptor(((ArrayType) type).getComponentType());
            case DECLARED -> "L" + elements.getBinaryName((TypeElement) ((DeclaredType) type).asElement())
                .toString().replace('.', '/') + ";";
            case TYPEVAR, WILDCARD, INTERSECTION -> descriptor(types.erasure(type));
            default -> "!unresolved:" + type;
        };
    }

    private String elementDescriptor(Element element) {
        if (element instanceof ExecutableElement executable) {
            StringBuilder result = new StringBuilder("(");
            for (VariableElement parameter : executable.getParameters()) {
                result.append(descriptor(types.erasure(parameter.asType())));
            }
            return result.append(')').append(element.getKind() == ElementKind.CONSTRUCTOR
                ? "V" : descriptor(types.erasure(executable.getReturnType()))).toString();
        }
        if (element instanceof VariableElement variable) return descriptor(types.erasure(variable.asType()));
        if (element instanceof TypeElement type) {
            return "L" + elements.getBinaryName(type).toString().replace('.', '/') + ";";
        }
        return null;
    }

    private static TypeElement enclosingType(Element element) {
        while (element != null && !(element instanceof TypeElement)) element = element.getEnclosingElement();
        return (TypeElement) element;
    }

    private TypeElement ownerOf(Site site, Element element) {
        TypeElement owner = enclosingType(element);
        TreePath parent = site.path.getParentPath();
        while (parent != null && owner == null) {
            owner = enclosingType(trees.getElement(parent));
            parent = parent.getParentPath();
        }
        return owner;
    }

    private Map<String, Object> explicitRow(Site site, Element element) throws Exception {
        TypeElement owner = ownerOf(site, element);
        Map<String, Object> row = object(
            "origin", "explicit_source", "relative_path", relativePaths.get(site.unit),
            "source_sha256", sourceHashes.get(site.unit), "parse_ordinal", site.ordinal,
            "kind", site.kind, "tree_kind", site.tree.getKind().toString(),
            "element_kind", element == null ? null : element.getKind().toString(),
            "element_resolved", element != null,
            "owner_binary", owner == null ? null : elements.getBinaryName(owner).toString(),
            "name", element == null ? null : element.getSimpleName().toString(),
            "erased_descriptor", elementDescriptor(element),
            "declared_type", element == null ? null : element.asType().toString(),
            "parse_tree_modifier_flags", site.parseModifierFlags,
            "effective_modifiers", element == null ? List.of()
                : element.getModifiers().stream().map(Object::toString).sorted().toList(),
            "span", site.originalSpan, "body_or_initializer_span", site.bodySpan,
            "has_source_body_or_initializer", site.bodySpan != null, "written_type", site.writtenType);
        if (site.tree instanceof MethodTree) row.put("type_parameters", site.typeParameters);
        if (site.tree instanceof ClassTree declaration) {
            TypeElement enclosing = element == null ? null : enclosingType(element.getEnclosingElement());
            row.put("type_parameters", site.typeParameters);
            row.put("written_name", declaration.getSimpleName().toString());
            row.put("enclosing_owner_binary", enclosing == null ? null : elements.getBinaryName(enclosing).toString());
        }
        if (element instanceof VariableElement variable) {
            if (variable.getKind() == ElementKind.ENUM_CONSTANT) addEnumInitializerAnchor(row, site);
            Object constant = variable.getConstantValue();
            row.put("constant_value", constant);
            row.put("constant_value_boxed_kind", constant == null ? null : constant.getClass().getName());
        }
        row.put("id_sha256", sha256(json(row).getBytes(StandardCharsets.UTF_8)));
        return row;
    }

    private static void addEnumInitializerAnchor(Map<String, Object> row, Site site) {
        row.put("initializer_origin", "javac_enum_construction_anchored_to_constant_declaration");
        row.put("enum_constant_initialization_anchor", site.originalSpan);
        row.put("javac_initializer_tree_span", site.bodySpan);
        // javac creates a NewClassTree even for a constant with no argument text.
        if (site.bodySpan != null && !Boolean.TRUE.equals(site.bodySpan.get("valid"))) {
            row.put("body_or_initializer_span", null);
            row.put("has_source_body_or_initializer", false);
        }
    }

    private List<Map<String, Object>> derivedRows(List<TypeElement> owners, Set<Element> explicit) {
        List<Map<String, Object>> result = new ArrayList<>();
        for (TypeElement owner : owners) {
            for (Element element : owner.getEnclosedElements()) {
                if (explicit.contains(element)) continue;
                result.add(object("origin", "javac_analyzed_not_explicit_parse_member",
                    "owner_binary", elements.getBinaryName(owner).toString(),
                    "kind", element.getKind().toString(), "name", element.getSimpleName().toString(),
                    "type", element.asType().toString(), "erased_descriptor", elementDescriptor(element),
                    "effective_modifiers", element.getModifiers().stream().map(Object::toString).sorted().toList(),
                    "has_javac_tree", trees.getTree(element) != null));
            }
        }
        return result;
    }

    private static List<Map<String, Object>> validateRows(List<Map<String, Object>> rows) {
        List<Map<String, Object>> issues = new ArrayList<>();
        Set<String> identities = new HashSet<>();
        for (Map<String, Object> row : rows) {
            Object id = row.get("id_sha256");
            if (!identities.add(id.toString())) issues.add(object("id", id, "reason", "duplicate_row_identity"));
            if (!Boolean.TRUE.equals(((Map<?, ?>) row.get("span")).get("valid"))) {
                issues.add(object("id", id, "reason", "invalid_source_span"));
            }
            if (Boolean.TRUE.equals(row.get("has_source_body_or_initializer"))
                && !Boolean.TRUE.equals(((Map<?, ?>) row.get("body_or_initializer_span")).get("valid"))) {
                issues.add(object("id", id, "reason", "invalid_body_or_initializer_span"));
            }
            if (row.get("owner_binary") == null) issues.add(object("id", id, "reason", "missing_owner"));
            boolean initializerBlock = row.get("kind").toString().endsWith("initializer");
            Object descriptor = row.get("erased_descriptor");
            if (!initializerBlock && (!Boolean.TRUE.equals(row.get("element_resolved"))
                || descriptor == null || descriptor.toString().contains("!unresolved:"))) {
                issues.add(object("id", id, "reason", "unresolved_declaration_element_or_descriptor"));
            }
        }
        return issues;
    }

    private int scan(JavacTask task, DiagnosticCollector<JavaFileObject> diagnostics, Path output) throws Exception {
        List<CompilationUnitTree> units = new ArrayList<>();
        task.parse().forEach(units::add);
        List<Site> sites = new ArrayList<>();
        List<Map<String, Object>> inputs = new ArrayList<>();
        for (CompilationUnitTree unit : units) {
            inputs.add(readInput(unit));
            freezeSites(unit, sites);
        }
        task.analyze();
        elements = task.getElements();
        types = task.getTypes();
        List<Map<String, Object>> rows = new ArrayList<>();
        List<TypeElement> owners = new ArrayList<>();
        Set<Element> explicit = Collections.newSetFromMap(new IdentityHashMap<>());
        for (Site site : sites) {
            Element element = trees.getElement(site.path);
            if (element != null) explicit.add(element);
            if (element instanceof TypeElement owner && site.tree instanceof ClassTree) owners.add(owner);
            rows.add(explicitRow(site, element));
        }
        List<Map<String, Object>> issues = validateRows(rows);
        List<Map<String, Object>> diagnosticRows = new ArrayList<>();
        boolean analyzed = true;
        for (Diagnostic<? extends JavaFileObject> diagnostic : diagnostics.getDiagnostics()) {
            if (diagnostic.getKind() == Diagnostic.Kind.ERROR) analyzed = false;
            diagnosticRows.add(object("kind", diagnostic.getKind().toString(), "code", diagnostic.getCode(),
                "position_utf16", diagnostic.getPosition(),
                "source", diagnostic.getSource() == null ? null : diagnostic.getSource().toUri().toString(),
                "message", diagnostic.getMessage(Locale.ROOT)));
        }
        Files.writeString(output, json(object("schema", 1, "metadata_valid", issues.isEmpty(),
            "row_validation_issues", issues,
            "purpose", "independent original source declaration metadata; no emission/body admission or production execution proof",
            "source_root", sourceRoot.toString(), "source_encoding", sourceEncoding.name(), "compiler_runtime", System.getProperty("java.runtime.version"),
            "analyze_success", analyzed, "inputs", inputs, "explicit_rows", rows,
            "derived_analyzed_members", derivedRows(owners, explicit), "diagnostics", diagnosticRows)) + "\n");
        return analyzed && issues.isEmpty() ? 0 : 2;
    }

    public static void main(String[] arguments) throws Exception {
        if (arguments.length < 2 || arguments.length == 4 || arguments.length > 5) {
            throw new IllegalArgumentException(
                    "usage: SourceDeclarationCensus SOURCE_ROOT OUTPUT.json [SOURCE_ENCODING [RELEASE EMPTY_PATH]]");
        }
        Path sourceRoot = Path.of(arguments[0]).toRealPath();
        Path output = Path.of(arguments[1]);
        Charset encoding = arguments.length >= 3 ? Charset.forName(arguments[2]) : StandardCharsets.UTF_8;
        List<String> options = new ArrayList<>(List.of("-proc:none", "-implicit:none", "-encoding", encoding.name()));
        if (arguments.length == 5) {
            options.addAll(List.of("--release", arguments[3],
                    "-classpath", arguments[4], "-sourcepath", arguments[4]));
        }
        List<Path> files;
        try (var paths = Files.walk(sourceRoot)) {
            files = paths.filter(path -> path.toString().endsWith(".java")).sorted().toList();
        }
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        if (compiler == null) throw new IllegalStateException("A full JDK is required");
        DiagnosticCollector<JavaFileObject> diagnostics = new DiagnosticCollector<>();
        try (StandardJavaFileManager manager = compiler.getStandardFileManager(
                diagnostics, Locale.ROOT, encoding)) {
            JavacTask task = (JavacTask) compiler.getTask(null, manager, diagnostics,
                options, null, manager.getJavaFileObjectsFromPaths(files));
            int status = new SourceDeclarationCensus(sourceRoot, encoding, task).scan(task, diagnostics, output);
            if (status != 0) System.exit(status);
        }
    }
}
