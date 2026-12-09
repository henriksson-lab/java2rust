import java.io.*;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.ByteBuffer;
import java.nio.charset.CodingErrorAction;
import java.nio.file.*;
import java.security.MessageDigest;
import java.util.*;
import javax.lang.model.element.*;
import javax.lang.model.type.*;
import javax.lang.model.util.*;
import javax.tools.*;
import com.sun.source.tree.*;
import com.sun.source.util.*;

/** Isolated metadata prototype: generate to private memory only; never executes source code. */
public final class OwnedBindingAnalysis {
    static String sha(byte[] value) throws Exception {
        return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(value));
    }
    static boolean suppressRecords;
    // Opt-in JVM execution facts do not change the legacy two-argument wire.
    static boolean jvmExecutableProfile;
    static final List<String[]> constructorArguments=new ArrayList<>();
    static void record(String kind, String... fields) {
        if(suppressRecords)return;
        StringJoiner line = new StringJoiner("\t");
        line.add(kind);
        for (String field : fields) line.add(Base64.getEncoder().encodeToString(field.getBytes(StandardCharsets.UTF_8)));
        System.out.println(line);
    }
    static final class SnapshotSource extends SimpleJavaFileObject {
        final byte[] originalBytes; final String text; final String encoding;
        SnapshotSource(String path,byte[] bytes,String encoding) throws IOException {
            super(Path.of(path).toUri(),JavaFileObject.Kind.SOURCE);
            this.encoding=encoding; originalBytes=bytes.clone();
            text=java.nio.charset.Charset.forName(encoding).newDecoder()
                .onMalformedInput(CodingErrorAction.REPORT).onUnmappableCharacter(CodingErrorAction.REPORT)
                .decode(ByteBuffer.wrap(originalBytes)).toString();
        }
        @Override public CharSequence getCharContent(boolean ignoreErrors) { return text; }
        @Override public InputStream openInputStream() { return new ByteArrayInputStream(originalBytes); }
    }
    static byte[] inputBytes(DataInputStream input,int maximum) throws IOException {
        int size=input.readInt();if(size<0||size>maximum)throw new IOException("invalid owned source snapshot size");
        byte[] bytes=input.readNBytes(size);if(bytes.length!=size)throw new EOFException("truncated owned source snapshot");return bytes;
    }
    static final class CaptureManager extends ForwardingJavaFileManager<StandardJavaFileManager> {
        final Map<String, String[]> dependencies = new TreeMap<>();
        final Map<String,ByteArrayOutputStream> generated=new TreeMap<>();
        @Override public JavaFileObject getJavaFileForOutput(Location location,String name,JavaFileObject.Kind kind,FileObject sibling)throws IOException {
            if(kind!=JavaFileObject.Kind.CLASS)throw new IOException("unsupported generated output kind");
            if(generated.containsKey(name))throw new IOException("duplicate generated class "+name);
            ByteArrayOutputStream bytes=new ByteArrayOutputStream();generated.put(name,bytes);
            return new SimpleJavaFileObject(URI.create("mem:///"+name.replace('.','/')+".class"),kind) {
                @Override public OutputStream openOutputStream(){return bytes;}
            };
        }

        CaptureManager(StandardJavaFileManager base) { super(base); }
        final class Captured extends ForwardingJavaFileObject<JavaFileObject> {
            final String binary;
            Captured(JavaFileObject file, String binary) { super(file); this.binary = binary; }
            JavaFileObject original() { return fileObject; }
            @Override public InputStream openInputStream() throws IOException {
                byte[] bytes;
                try (InputStream input = fileObject.openInputStream()) { bytes = input.readAllBytes(); }
                try { dependencies.put(binary + "@" + toUri(), new String[]{binary, toUri().toString(), sha(bytes)}); }
                catch (Exception error) { throw new IOException(error); }
                return new ByteArrayInputStream(bytes);
            }
        }
        JavaFileObject unwrap(JavaFileObject file) { return file instanceof Captured ? ((Captured) file).original() : file; }
        JavaFileObject wrap(JavaFileObject file, String binary) {
            return file == null || file.getKind() != JavaFileObject.Kind.CLASS ? file : new Captured(file, binary);
        }
        @Override public Iterable<JavaFileObject> list(Location location, String pkg, Set<JavaFileObject.Kind> kinds, boolean recurse) throws IOException {
            List<JavaFileObject> result = new ArrayList<>();
            for (JavaFileObject file : super.list(location, pkg, kinds, recurse)) result.add(wrap(file, super.inferBinaryName(location, file)));
            return result;
        }
        @Override public JavaFileObject getJavaFileForInput(Location location, String binary, JavaFileObject.Kind kind) throws IOException {
            return wrap(super.getJavaFileForInput(location, binary, kind), binary);
        }
        @Override public String inferBinaryName(Location location, JavaFileObject file) { return super.inferBinaryName(location, unwrap(file)); }
        @Override public boolean isSameFile(FileObject a, FileObject b) {
            if (a instanceof JavaFileObject) a = unwrap((JavaFileObject) a);
            if (b instanceof JavaFileObject) b = unwrap((JavaFileObject) b);
            return super.isSameFile(a, b);
        }
    }
    static class Scan extends TreePathScanner<Void, Void> {
        final Trees trees; final Elements elements; final Types types; final CompilationUnitTree unit;
        final String source; final SourcePositions positions;
        List<String[]> explicitTypeOperations;
        List<String[]> methodTypeParameters;
        @Override public Void visitTypeParameter(TypeParameterTree node,Void unused) {
            TreePath parent=getCurrentPath().getParentPath();
            if(methodTypeParameters!=null && parent!=null && parent.getLeaf() instanceof MethodTree
                && trees.getElement(getCurrentPath()) instanceof TypeParameterElement) {
                TypeParameterElement parameter=(TypeParameterElement)trees.getElement(getCurrentPath());
                Element declaration=parameter.getGenericElement();
                if(declaration instanceof ExecutableElement && declaration.getKind()==ElementKind.METHOD) {
                    ExecutableElement method=(ExecutableElement)declaration;TypeElement owner=(TypeElement)method.getEnclosingElement();
                    TreePath ownerPath=parent.getParentPath();
                    if(ownerPath!=null && ownerPath.getLeaf() instanceof ClassTree && !unrepresentedOperatorOwner(owner)) {
                        long ma=positions.getStartPosition(unit,parent.getLeaf()),mb=positions.getEndPosition(unit,parent.getLeaf());
                        long oa=positions.getStartPosition(unit,ownerPath.getLeaf()),ob=positions.getEndPosition(unit,ownerPath.getLeaf());
                        long pa=positions.getStartPosition(unit,node),pb=positions.getEndPosition(unit,node);
                        TypeMirror erased=types.erasure(parameter.asType());
                        methodTypeParameters.add(new String[]{unit.getSourceFile().toUri().toString(),Long.toString(ma),Long.toString(mb),source.substring((int)ma,(int)mb),method.getSimpleName().toString(),
                            Long.toString(oa),Long.toString(ob),source.substring((int)oa,(int)ob),elements.getBinaryName(owner).toString(),Integer.toString(method.getTypeParameters().indexOf(parameter)),
                            Long.toString(pa),Long.toString(pb),source.substring((int)pa,(int)pb),parameter.getSimpleName().toString(),describeTypeSelection(parameter.asType()),describeTypeSelection(erased),jvmTypeDescriptor(erased),"PUBLIC_JAVAC_METHOD_TYPE_PARAMETER_ERASURE_V1"});
                    }
                }
            }
            return super.visitTypeParameter(node,unused);
        }
        Scan(Trees trees, Elements elements, Types types, CompilationUnitTree unit) throws IOException {
            this.trees=trees; this.elements=elements; this.types=types; this.unit=unit;
            source=unit.getSourceFile().getCharContent(true).toString(); positions=trees.getSourcePositions();
        }
        // A lexical initializer is a real direct BlockTree, never an executable.
        // Child callables/classes terminate the search even when lexically nested
        // inside the block. Their TYPE observations belong to their own scopes.
        final class InitializerScope {
            final BlockTree block; final ClassTree declaration; final TypeElement owner;
            final long start,end,classStart,classEnd; final int ordinal;
            InitializerScope(BlockTree block,ClassTree declaration,TypeElement owner,int ordinal) {
                this.block=block;this.declaration=declaration;this.owner=owner;this.ordinal=ordinal;
                start=positions.getStartPosition(unit,block);end=positions.getEndPosition(unit,block);
                classStart=positions.getStartPosition(unit,declaration);classEnd=positions.getEndPosition(unit,declaration);
                if(classStart<0||start<classStart||end<=start||classEnd<end||classEnd>source.length())
                    throw new IllegalStateException("initializer has no exact original span");
            }
        }
        InitializerScope initializerScope(TreePath path) {
            for(TreePath cursor=path;cursor!=null;cursor=cursor.getParentPath()) {
                Tree node=cursor.getLeaf();TreePath parent=cursor.getParentPath();
                if(node instanceof MethodTree||node instanceof LambdaExpressionTree)return null;
                if(node instanceof BlockTree&&parent!=null&&parent.getLeaf() instanceof ClassTree) {
                    BlockTree block=(BlockTree)node;if(block.isStatic())return null;
                    Element actual=trees.getElement(parent);
                    if(!(actual instanceof TypeElement))throw new IllegalStateException("initializer owner unavailable");
                    int ordinal=0;boolean found=false;
                    for(Tree member:((ClassTree)parent.getLeaf()).getMembers()) {
                        if(!(member instanceof BlockTree)||((BlockTree)member).isStatic())continue;
                        if(member==block){found=true;break;}ordinal++;
                    }
                    if(!found)throw new IllegalStateException("initializer not in exact original owner");
                    return new InitializerScope(block,(ClassTree)parent.getLeaf(),(TypeElement)actual,ordinal);
                }
                if(node instanceof ClassTree)return null;
            }
            return null;
        }
        // A real named executable body owns its own TYPE channel. Lambdas
        // remain structurally anchored within that body; class boundaries stop
        // lookup and never borrow an enclosing callable's receipt.
        final class CallableScope {
            final MethodTree method; final BlockTree block; final TypeElement owner;
            final long start,end,methodStart,methodEnd; final String kind;
            CallableScope(MethodTree method,TypeElement owner) {
                this.method=method;this.block=method.getBody();this.owner=owner;
                start=positions.getStartPosition(unit,block);end=positions.getEndPosition(unit,block);
                methodStart=positions.getStartPosition(unit,method);methodEnd=positions.getEndPosition(unit,method);
                kind=method.getReturnType()==null?"CONSTRUCTOR":"METHOD";
            }
            boolean original(){return methodStart>=0&&start>=methodStart&&end>start&&methodEnd>=end&&methodEnd<=source.length();}
        }
        CallableScope callableScope(TreePath path) {
            for(TreePath cursor=path;cursor!=null;cursor=cursor.getParentPath()) {
                Tree node=cursor.getLeaf();
                if(node instanceof MethodTree) {
                    MethodTree method=(MethodTree)node;if(method.getBody()==null)return null;
                    Element element=trees.getElement(cursor);
                    if(!(element instanceof ExecutableElement)||!(element.getEnclosingElement() instanceof TypeElement))return null;
                    TypeElement owner=(TypeElement)element.getEnclosingElement();
                    if(owner.getNestingKind()!=NestingKind.TOP_LEVEL&&owner.getNestingKind()!=NestingKind.MEMBER)return null;
                    CallableScope scope=new CallableScope(method,owner);
                    long at=positions.getStartPosition(unit,path.getLeaf()),to=positions.getEndPosition(unit,path.getLeaf());
                    return scope.original()&&at>=scope.start&&to<=scope.end?scope:null;
                }
                if(node instanceof ClassTree)return null;
            }
            return null;
        }
        void emitCallableBinders(CallableScope scope,TreePath path) {
            for(TreePath ancestor=path;ancestor!=null;ancestor=ancestor.getParentPath()) {
                Tree declaration=ancestor.getLeaf();List<? extends TypeParameterTree> parameters;String kind;
                if(declaration instanceof ClassTree){parameters=((ClassTree)declaration).getTypeParameters();kind="CLASS";}
                else if(declaration instanceof MethodTree){parameters=((MethodTree)declaration).getTypeParameters();kind=((MethodTree)declaration).getReturnType()==null?"CONSTRUCTOR":"METHOD";}
                else continue;
                long a=positions.getStartPosition(unit,declaration),b=positions.getEndPosition(unit,declaration);
                if(a<0||a>scope.start||b<scope.end)throw new IllegalStateException("callable binder lacks exact lexical owner");
                for(TypeParameterTree parameter:parameters){
                    TreePath selected=TreePath.getPath(unit,parameter);Element actual=selected==null?null:trees.getElement(selected);
                    if(!(actual instanceof TypeParameterElement)||!((TypeParameterElement)actual).getGenericElement().equals(trees.getElement(ancestor)))throw new IllegalStateException("callable lexical binder mismatch");
                    long c=positions.getStartPosition(unit,parameter),d=positions.getEndPosition(unit,parameter);
                    if(c<a||d<=c||d>b)throw new IllegalStateException("callable binder lacks original span");
                    TypeParameterElement binder=(TypeParameterElement)actual;
                    record("CALLABLE_BINDER",unit.getSourceFile().toUri().toString(),Long.toString(scope.start),Long.toString(scope.end),Long.toString(c),Long.toString(d),Long.toString(a),Long.toString(b),kind,
                        owner(binder.getGenericElement())+":"+binder.getSimpleName(),binder.getSimpleName().toString(),source.substring((int)c,(int)d));
                }
            }
        }
        @Override public Void visitBlock(BlockTree node,Void value) {
            InitializerScope scope=initializerScope(getCurrentPath());
            if(scope!=null&&scope.block==node) {
                record("INIT_SCOPE",unit.getSourceFile().toUri().toString(),Long.toString(scope.classStart),
                    Long.toString(scope.classEnd),Long.toString(scope.start),Long.toString(scope.end),
                    Integer.toString(scope.ordinal),elements.getBinaryName(scope.owner).toString(),
                    source.substring((int)scope.start,(int)scope.end));
                // These are real lexical ancestor type-parameter declarations,
                // not an executable invented for the initializer. In particular
                // an anonymous class can retain its enclosing callable binder.
                for(TreePath ancestor=getCurrentPath().getParentPath();ancestor!=null;ancestor=ancestor.getParentPath()) {
                    Tree declaration=ancestor.getLeaf();
                    List<? extends TypeParameterTree> parameters;
                    String kind;
                    if(declaration instanceof ClassTree) {parameters=((ClassTree)declaration).getTypeParameters();kind="CLASS";}
                    else if(declaration instanceof MethodTree) {parameters=((MethodTree)declaration).getTypeParameters();kind=((MethodTree)declaration).getReturnType()==null?"CONSTRUCTOR":"METHOD";}
                    else continue;
                    long ownerStart=positions.getStartPosition(unit,declaration),ownerEnd=positions.getEndPosition(unit,declaration);
                    if(ownerStart<0||ownerStart>scope.start||ownerEnd<scope.end)
                        throw new IllegalStateException("initializer binder owner is not an original lexical ancestor");
                    for(TypeParameterTree parameter:parameters) {
                        TreePath path=TreePath.getPath(unit,parameter);Element actual=path==null?null:trees.getElement(path);
                        if(!(actual instanceof TypeParameterElement)||!(((TypeParameterElement)actual).getGenericElement().equals(trees.getElement(ancestor))))
                            throw new IllegalStateException("initializer lexical binder has no exact declared element");
                        long a=positions.getStartPosition(unit,parameter),b=positions.getEndPosition(unit,parameter);
                        if(a<ownerStart||b<=a||b>ownerEnd)throw new IllegalStateException("initializer lexical binder has no original anchor");
                        TypeParameterElement binder=(TypeParameterElement)actual;
                        record("INIT_BINDER",unit.getSourceFile().toUri().toString(),Long.toString(scope.start),Long.toString(scope.end),
                            Long.toString(a),Long.toString(b),Long.toString(ownerStart),Long.toString(ownerEnd),kind,
                            owner(binder.getGenericElement())+":"+binder.getSimpleName(),binder.getSimpleName().toString(),source.substring((int)a,(int)b));
                    }
                }
            }
            CallableScope callable=scope==null?callableScope(getCurrentPath()):null;
            if(callable!=null&&callable.block==node){
                record("CALLABLE_SCOPE",unit.getSourceFile().toUri().toString(),Long.toString(callable.methodStart),Long.toString(callable.methodEnd),Long.toString(callable.start),Long.toString(callable.end),callable.kind,
                    elements.getBinaryName(callable.owner).toString(),source.substring((int)callable.start,(int)callable.end));
                emitCallableBinders(callable,getCurrentPath().getParentPath());
            }
            return super.visitBlock(node,value);
        }
        void emitInitializerType(String role,Tree node) {
            if(node==null)return;
            InitializerScope scope=initializerScope(getCurrentPath());
            CallableScope callable=scope==null?callableScope(getCurrentPath()):null;
            if(scope==null&&callable==null)return;
            long scopeStart=scope!=null?scope.start:callable.start,scopeEnd=scope!=null?scope.end:callable.end;
            if(callable!=null&&role.equals("LOCAL")){
                Element variable=trees.getElement(getCurrentPath());
                if(!(variable instanceof VariableElement)||variable.getKind()!=ElementKind.LOCAL_VARIABLE)return;
            }
            long a=positions.getStartPosition(unit,node),b=positions.getEndPosition(unit,node);
            if(callable!=null&&(a<scopeStart||b<=a||b>scopeEnd))return;
            if(a<scopeStart||b<=a||b>scopeEnd)
                throw new IllegalStateException("initializer TYPE role is not original source");
            Tree anchor=getCurrentPath().getLeaf();
            long anchorStart=positions.getStartPosition(unit,anchor),anchorEnd=positions.getEndPosition(unit,anchor);
            if(anchorStart<scopeStart||anchorEnd<anchorStart||anchorEnd>scopeEnd)
                throw new IllegalStateException("initializer TYPE role has no exact anchor");
            TreePath path=TreePath.getPath(unit,node);
            if(path==null)throw new IllegalStateException("initializer TYPE has no exact tree path");
            Element actual=trees.getElement(path);
            String provenance=(role.equals("QUALIFIER")||role.equals("REFERENCE_QUALIFIER"))?
                (actual instanceof TypeElement||actual instanceof TypeParameterElement?"TYPE":actual instanceof PackageElement?"PACKAGE":"VALUE"):
                source.substring((int)a,(int)b).equals("var")?"INFERRED":"WRITTEN";
            if(role.equals("NEW_WRITTEN")&&node instanceof ParameterizedTypeTree
                    &&((ParameterizedTypeTree)node).getTypeArguments().isEmpty())provenance="WRITTEN_DIAMOND";
            record(scope!=null?"INIT_TYPE":"CALLABLE_TYPE",unit.getSourceFile().toUri().toString(),Long.toString(scopeStart),Long.toString(scopeEnd),
                role,Long.toString(a),Long.toString(b),Long.toString(anchorStart),Long.toString(anchorEnd),source.substring((int)a,(int)b),
                describeTypeSelection(trees.getTypeMirror(path)),actual==null?"":owner(actual),
                actual==null?"":actual.getKind().toString(),provenance);
        }
        @Override public Void visitConditionalExpression(ConditionalExpressionTree node,Void value) {
            emitExecutableConditional(node);
            return super.visitConditionalExpression(node,value);
        }
        @Override public Void visitTypeCast(TypeCastTree node,Void value) {
            emitInitializerType("CAST",node.getType());
            emitTypeOperation(node,node.getExpression(),node.getType(),"CAST",false);
            return super.visitTypeCast(node,value);
        }
        @Override public Void visitInstanceOf(InstanceOfTree node,Void value) {
            if(node.getType()!=null)emitInitializerType("INSTANCEOF",node.getType());
            Tree written=node.getType();
            if(written==null && node.getPattern() instanceof BindingPatternTree)written=((BindingPatternTree)node.getPattern()).getVariable().getType();
            if(written!=null)emitTypeOperation(node,node.getExpression(),written,"INSTANCEOF",node.getPattern()!=null);
            return super.visitInstanceOf(node,value);
        }
        @Override public Void visitNewArray(NewArrayTree node,Void value) {
            emitInitializerType("ARRAY_ELEMENT",node.getType());return super.visitNewArray(node,value);
        }
        @Override public Void visitIdentifier(IdentifierTree node,Void value) {
            if(!node.getName().contentEquals("this")&&!node.getName().contentEquals("super"))emitExecutableField(node);
            return super.visitIdentifier(node,value);
        }
        @Override public Void visitMemberSelect(MemberSelectTree node,Void value) {
            if(!node.getIdentifier().contentEquals("class")&&!node.getIdentifier().contentEquals("this")&&!node.getIdentifier().contentEquals("super"))emitExecutableField(node);
            if(node.getIdentifier().contentEquals("class"))emitExecutableClassLiteral(node);
            emitInitializerType(node.getIdentifier().contentEquals("class")?"CLASS_LITERAL":"QUALIFIER",node.getExpression());
            return super.visitMemberSelect(node,value);
        }
        @Override public Void visitMemberReference(MemberReferenceTree node,Void value) {
            emitInitializerType("REFERENCE_QUALIFIER",node.getQualifierExpression());
            if(node.getTypeArguments()!=null)
                for(Tree argument:node.getTypeArguments())emitInitializerType("REFERENCE_TYPE_ARGUMENT",argument);
            return super.visitMemberReference(node,value);
        }
        @Override public Void visitAnnotation(AnnotationTree node,Void value) {
            emitInitializerType("ANNOTATION",node.getAnnotationType());return super.visitAnnotation(node,value);
        }
        @Override public Void visitMethodInvocation(MethodInvocationTree node,Void value) {
            for(Tree argument:node.getTypeArguments())emitInitializerType("CALL_TYPE_ARGUMENT",argument);
            Tree select=node.getMethodSelect();
            String name=select instanceof IdentifierTree?((IdentifierTree)select).getName().toString():
                select instanceof MemberSelectTree?((MemberSelectTree)select).getIdentifier().toString():"";
            if(name.equals("this")||name.equals("super"))emitConstructorEdge(node,name.equals("this")?"THIS":"SUPER");
            else emitExecutableEdge(node,false);
            return super.visitMethodInvocation(node,value);
        }
        String executableDescriptor(ExecutableElement constructor) {
            ExecutableType erased=(ExecutableType)types.erasure(constructor.asType());
            StringBuilder out=new StringBuilder("(");
            for(TypeMirror parameter:erased.getParameterTypes())out.append(jvmTypeDescriptor(parameter));
            return out.append(")V").toString();
        }
        String jvmTypeDescriptor(TypeMirror mirror) {
            TypeMirror type=types.erasure(mirror);
            switch(type.getKind()) {
                case VOID:return "V"; case NULL:return "NULL"; case BOOLEAN:return "Z"; case BYTE:return "B"; case CHAR:return "C";
                case SHORT:return "S"; case INT:return "I"; case LONG:return "J";
                case FLOAT:return "F"; case DOUBLE:return "D";
                case ARRAY:return "["+jvmTypeDescriptor(((ArrayType)type).getComponentType());
                case DECLARED:return "L"+elements.getBinaryName((TypeElement)((DeclaredType)type).asElement()).toString().replace('.','/')+";";
                default:throw new IllegalStateException("unproved constructor descriptor type: "+type);
            }
        }
        String modifiers(Element element) {
            return element.getModifiers().stream().map(Enum::name).sorted().collect(java.util.stream.Collectors.joining(","));
        }
        String nestHost(TypeElement owner) {
            while(owner.getEnclosingElement() instanceof TypeElement)owner=(TypeElement)owner.getEnclosingElement();
            return elements.getBinaryName(owner).toString();
        }
        // A compiler-generated default caller has a class anchor and no
        // original callable or call-site span.
        void emitConstructorEdge(Tree node,String kind) {
            TreePath callerPath=getCurrentPath().getParentPath();
            while(callerPath!=null && !(callerPath.getLeaf() instanceof MethodTree)) {
                if(callerPath.getLeaf() instanceof ClassTree)return;
                callerPath=callerPath.getParentPath();
            }
            if(callerPath==null)return;
            MethodTree caller=(MethodTree)callerPath.getLeaf();
            long ca=positions.getStartPosition(unit,caller),cb=positions.getEndPosition(unit,caller);
            boolean writtenCaller=ca>=0&&cb>ca&&cb<=source.length();
            Element callerElement=trees.getElement(callerPath),selected=trees.getElement(getCurrentPath());
            if(!(callerElement instanceof ExecutableElement)||!(callerElement.getEnclosingElement() instanceof TypeElement)
                ||!(selected instanceof ExecutableElement)||selected.getKind()!=ElementKind.CONSTRUCTOR)return;
            TypeElement callerOwner=(TypeElement)callerElement.getEnclosingElement();
            TreePath ownerPath=trees.getPath(callerOwner);
            if(ownerPath==null||ownerPath.getCompilationUnit()!=unit)return;
            long oa=positions.getStartPosition(unit,ownerPath.getLeaf()),ob=positions.getEndPosition(unit,ownerPath.getLeaf());
            if(oa<0||ob<=oa||ob>source.length())return;
            if(!writtenCaller) {
                if(!kind.equals("SUPER")||cb!=-1||caller.getReturnType()!=null
                    ||callerElement.getKind()!=ElementKind.CONSTRUCTOR
                    ||callerOwner.getKind()!=ElementKind.CLASS
                    ||unrepresentedOperatorOwner(callerOwner)
                    ||!((ExecutableElement)callerElement).getParameters().isEmpty()
                    ||!(ownerPath.getLeaf() instanceof ClassTree))return;
                for(Tree member:((ClassTree)ownerPath.getLeaf()).getMembers()) {
                    if(member instanceof MethodTree&&((MethodTree)member).getReturnType()==null
                        &&member!=caller)return;
                }
            }
            long sa=positions.getStartPosition(unit,node),sb=positions.getEndPosition(unit,node);
            boolean originalSite=writtenCaller&&sa>=ca&&sb>sa&&sb<=cb;
            if(!originalSite) {
                if(!kind.equals("SUPER")||caller.getReturnType()!=null)return;
                kind="IMPLICIT_SUPER";
            }
            ExecutableElement target=(ExecutableElement)selected;
            if(!(target.getEnclosingElement() instanceof TypeElement))return;
            TypeElement targetOwner=(TypeElement)target.getEnclosingElement();
            TreePath targetTypePath=trees.getPath(targetOwner),targetPath=trees.getPath(target);
            String origin="CLASS",uri="",ta="",tb="",slice="",toa="",tob="",typeSlice="";
            if(targetTypePath!=null) {
                CompilationUnitTree targetUnit=targetTypePath.getCompilationUnit();
                try {
                    String text=targetUnit.getSourceFile().getCharContent(true).toString();
                    long a=positions.getStartPosition(targetUnit,targetTypePath.getLeaf()),b=positions.getEndPosition(targetUnit,targetTypePath.getLeaf());
                    if(a<0||b<=a||b>text.length())throw new IllegalStateException("SOURCE constructor owner has no original declaration");
                    uri=targetUnit.getSourceFile().toUri().toString();toa=Long.toString(a);tob=Long.toString(b);typeSlice=text.substring((int)a,(int)b);
                    boolean explicitConstructor=false;
                    if(targetTypePath.getLeaf() instanceof ClassTree)for(Tree member:((ClassTree)targetTypePath.getLeaf()).getMembers()) {
                        if(member instanceof MethodTree && ((MethodTree)member).getReturnType()==null) {
                            long ma=positions.getStartPosition(targetUnit,member),mb=positions.getEndPosition(targetUnit,member);
                            explicitConstructor|=ma>=0&&mb>ma;
                        }
                    }
                    origin=targetOwner.getKind()==ElementKind.CLASS && !explicitConstructor
                        && targetOwner.getNestingKind()!=NestingKind.ANONYMOUS?"SOURCE_IMPLICIT_DEFAULT":"SOURCE_UNPOSITIONED";
                    if(targetPath!=null) {
                        a=positions.getStartPosition(targetUnit,targetPath.getLeaf());b=positions.getEndPosition(targetUnit,targetPath.getLeaf());
                        if(a>=0&&b>a&&b<=text.length()) {
                            origin="SOURCE_DECLARED";ta=Long.toString(a);tb=Long.toString(b);slice=text.substring((int)a,(int)b);
                        }
                    }
                }catch(IOException error){throw new java.io.UncheckedIOException(error);}
            }
            record(writtenCaller?"CONSTRUCTOR_EDGE_V1":"DEFAULT_CONSTRUCTOR_SUPER_V1",
                unit.getSourceFile().toUri().toString(),
                !writtenCaller?"IMPLICIT_DEFAULT":caller.getReturnType()==null?"CONSTRUCTOR":"METHOD",
                writtenCaller?Long.toString(ca):"",writtenCaller?Long.toString(cb):"",
                writtenCaller?source.substring((int)ca,(int)cb):"",elements.getBinaryName(callerOwner).toString(),
                Long.toString(oa),Long.toString(ob),source.substring((int)oa,(int)ob),kind,
                originalSite?Long.toString(sa):"",originalSite?Long.toString(sb):"",originalSite?source.substring((int)sa,(int)sb):"",
                elements.getBinaryName(targetOwner).toString(),elements.getModuleOf(targetOwner).getQualifiedName().toString(),origin,
                executableDescriptor(target),modifiers(target),modifiers(targetOwner),uri,ta,tb,slice,toa,tob,typeSlice,
                elements.getPackageOf(callerOwner).getQualifiedName().toString(),elements.getModuleOf(callerOwner).getQualifiedName().toString(),
                nestHost(callerOwner),nestHost(targetOwner),targetOwner.getNestingKind().name(),"DECLARED_ERASURE");
            if(jvmExecutableProfile&&!suppressRecords&&originalSite&&caller.getReturnType()==null&&node instanceof MethodInvocationTree
                &&(kind.equals("THIS")||kind.equals("SUPER")))
                emitConstructorArguments(callerPath,(ExecutableElement)callerElement,callerOwner,(MethodInvocationTree)node,target,kind);
        }
        boolean constructorFrameReadonly(TreePath callerPath,ExecutableElement caller) {
            Set<Element> parameters=Collections.newSetFromMap(new IdentityHashMap<>());parameters.addAll(caller.getParameters());final boolean[] readonly={true};
            new TreePathScanner<Void,Void>() {
                void assigned(ExpressionTree lhs){Element selected=trees.getElement(new TreePath(getCurrentPath(),lhs));if(parameters.contains(selected))readonly[0]=false;}
                @Override public Void visitAssignment(AssignmentTree node,Void v){assigned(node.getVariable());return super.visitAssignment(node,v);}
                @Override public Void visitCompoundAssignment(CompoundAssignmentTree node,Void v){assigned(node.getVariable());return super.visitCompoundAssignment(node,v);}
                @Override public Void visitUnary(UnaryTree node,Void v){switch(node.getKind()){case PREFIX_INCREMENT:case POSTFIX_INCREMENT:case PREFIX_DECREMENT:case POSTFIX_DECREMENT:assigned(node.getExpression());default:break;}return super.visitUnary(node,v);}
            }.scan(callerPath,null);return readonly[0];
        }
        void emitConstructorArguments(TreePath callerPath,ExecutableElement caller,TypeElement callerOwner,MethodInvocationTree call,ExecutableElement selected,String kind) {
            MethodTree declaration=(MethodTree)callerPath.getLeaf();long ca=positions.getStartPosition(unit,declaration),cb=positions.getEndPosition(unit,declaration);
            TreePath ownerPath=trees.getPath(callerOwner);long oa=positions.getStartPosition(unit,ownerPath.getLeaf()),ob=positions.getEndPosition(unit,ownerPath.getLeaf());
            long sa=positions.getStartPosition(unit,call),sb=positions.getEndPosition(unit,call);TypeElement targetOwner=(TypeElement)selected.getEnclosingElement();
            TypeMirror type=trees.getTypeMirror(new TreePath(getCurrentPath(),call.getMethodSelect()));ExecutableType instantiated=type instanceof ExecutableType?(ExecutableType)type:null;
            boolean readonly=constructorFrameReadonly(callerPath,caller);String frontier="";
            boolean ordinary=targetOwner.getKind()==ElementKind.CLASS&&(targetOwner.getNestingKind()==NestingKind.TOP_LEVEL||targetOwner.getNestingKind()==NestingKind.MEMBER&&targetOwner.getModifiers().contains(Modifier.STATIC));
            boolean ordinaryCaller=callerOwner.getKind()==ElementKind.CLASS&&(callerOwner.getNestingKind()==NestingKind.TOP_LEVEL||callerOwner.getNestingKind()==NestingKind.MEMBER&&callerOwner.getModifiers().contains(Modifier.STATIC));
            if(unrepresentedOperatorOwner(callerOwner)||unrepresentedOperatorOwner(targetOwner)||!ordinary||!ordinaryCaller)frontier="unrepresented/hidden constructor frame";
            if(!call.getTypeArguments().isEmpty()||call.getMethodSelect() instanceof MemberSelectTree)frontier="qualified/generic constructor chain syntax unsupported";
            if(instantiated==null)frontier="constructor method-select ExecutableType unavailable";
            if(!readonly)frontier="constructor parameter rebinding needs a shared pre-this frame";
            List<? extends TypeMirror> formals=instantiated==null?List.of():instantiated.getParameterTypes();
            if(formals.size()!=call.getArguments().size())frontier="expanded constructor chain arguments unsupported";
            for(int i=0;i<call.getArguments().size();i++) {
                ExpressionTree argument=call.getArguments().get(i);long a=positions.getStartPosition(unit,argument),b=positions.getEndPosition(unit,argument);
                TypeMirror actual=trees.getTypeMirror(new TreePath(getCurrentPath(),argument)),formal=i<formals.size()?formals.get(i):null;
                String conversion=formal==null?null:argumentConversion(i,actual,formal),reason=frontier;
                if(conversion==null&&reason.isEmpty())reason="unsupported constructor chain conversion at argument "+i;
                constructorArguments.add(new String[]{unit.getSourceFile().toUri().toString(),Long.toString(ca),Long.toString(cb),source.substring((int)ca,(int)cb),elements.getBinaryName(callerOwner).toString(),
                    Long.toString(oa),Long.toString(ob),source.substring((int)oa,(int)ob),kind,Long.toString(sa),Long.toString(sb),source.substring((int)sa,(int)sb),Integer.toString(i),Integer.toString(call.getArguments().size()),
                    Long.toString(a),Long.toString(b),source.substring((int)a,(int)b),elements.getBinaryName(targetOwner).toString(),elements.getModuleOf(targetOwner).getQualifiedName().toString(),descriptorOf((ExecutableType)types.erasure(selected.asType())),
                    instantiated==null?"":descriptorOf(instantiated),jvmTypeDescriptor(actual),formal==null?"":jvmTypeDescriptor(formal),conversion==null?"":conversion,Boolean.toString(readonly),instantiated==null?"UNAVAILABLE":"SELECT_EXECUTABLE_V1",reason,"PUBLIC_JAVAC_CHAIN_ARGUMENT_V1",Integer.toString(selected.getTypeParameters().size()),describeTypeSelection(actual),formal==null?"":describeTypeSelection(formal)});
            }
        }
        String descriptorOf(ExecutableType type) {
            StringBuilder out=new StringBuilder("(");
            for(TypeMirror p:type.getParameterTypes())out.append(jvmTypeDescriptor(p));
            return out.append(")").append(jvmTypeDescriptor(type.getReturnType())).toString();
        }
        static final class ExecutableContext {
            final String kind,name;final TypeElement owner;final long start,end,ownerStart,ownerEnd;
            ExecutableContext(String kind,String name,TypeElement owner,long start,long end,long ownerStart,long ownerEnd){this.kind=kind;this.name=name;this.owner=owner;this.start=start;this.end=end;this.ownerStart=ownerStart;this.ownerEnd=ownerEnd;}
        }
        ExecutableContext executableContext(Tree node) {
            TreePath at=getCurrentPath().getParentPath(),contextPath=null,ownerPath=null;
            Tree contextTree=null;String contextKind="",contextName="";
            while(at!=null) {
                Tree t=at.getLeaf();
                if(t instanceof MethodTree) {
                    contextPath=at;contextTree=t;contextKind=((MethodTree)t).getReturnType()==null?"CONSTRUCTOR":"METHOD";break;
                }
                if(t instanceof VariableTree && trees.getElement(at) instanceof VariableElement
                    && trees.getElement(at).getKind()==ElementKind.FIELD) {
                    VariableTree field=(VariableTree)t;
                    if(field.getInitializer()==null)return null;
                    contextPath=at;contextTree=field.getInitializer();contextKind="FIELD_INITIALIZER";contextName=field.getName().toString();break;
                }
                if(t instanceof BlockTree && at.getParentPath()!=null && at.getParentPath().getLeaf() instanceof ClassTree) {
                    contextPath=at;contextTree=t;contextKind=((BlockTree)t).isStatic()?"STATIC_INITIALIZER":"INSTANCE_INITIALIZER";break;
                }
                if(t instanceof ClassTree)return null;
                at=at.getParentPath();
            }
            if(contextPath==null)return null;
            at=contextPath.getParentPath();while(at!=null && !(at.getLeaf() instanceof ClassTree))at=at.getParentPath();
            if(at==null)return null;ownerPath=at;
            Element enclosing=trees.getElement(ownerPath);if(!(enclosing instanceof TypeElement))return null;
            TypeElement callerOwner=(TypeElement)enclosing;
            long ca=positions.getStartPosition(unit,contextTree),cb=positions.getEndPosition(unit,contextTree);
            long oa=positions.getStartPosition(unit,ownerPath.getLeaf()),ob=positions.getEndPosition(unit,ownerPath.getLeaf());
            long sa=positions.getStartPosition(unit,node),sb=positions.getEndPosition(unit,node);
            if(ca<0||cb<=ca||cb>source.length()||oa<0||ob<=oa||ob>source.length()||sa<ca||sb<=sa||sb>cb)return null;
            return new ExecutableContext(contextKind,contextName,callerOwner,ca,cb,oa,ob);
        }
        String constantPayload(Object value) {
            if(value instanceof String) {
                StringBuilder out=new StringBuilder();String text=(String)value;
                for(int i=0;i<text.length();i++)out.append(String.format(java.util.Locale.ROOT,"%04x",(int)text.charAt(i)));
                return out.toString();
            }
            if(value instanceof Character)return Integer.toString((int)((Character)value).charValue());
            if(value instanceof Float)return Integer.toUnsignedString(Float.floatToRawIntBits((Float)value),16);
            if(value instanceof Double)return Long.toUnsignedString(Double.doubleToRawLongBits((Double)value),16);
            return value==null?"":String.valueOf(value);
        }
        void emitExecutableField(Tree node) {
            if(!(node instanceof IdentifierTree)&&!(node instanceof MemberSelectTree))return;
            // Array.length is a JVM array operation, not an ordinary member
            // of javac's synthetic array class. Keep its existing array path.
            if(node instanceof MemberSelectTree&&((MemberSelectTree)node).getIdentifier().contentEquals("length")) {
                TreePath receiverPath=new TreePath(getCurrentPath(),((MemberSelectTree)node).getExpression());
                TypeMirror receiverType=trees.getTypeMirror(receiverPath);
                if(receiverType!=null&&receiverType.getKind()==TypeKind.ARRAY)return;
            }
            Element element=trees.getElement(getCurrentPath());
            if(!(element instanceof VariableElement)||!(element.getEnclosingElement() instanceof TypeElement)
                ||!(element.getKind()==ElementKind.FIELD||element.getKind()==ElementKind.ENUM_CONSTANT))return;
            ExecutableContext c=executableContext(node);if(c==null)return;
            VariableElement variable=(VariableElement)element;TypeElement targetOwner=(TypeElement)variable.getEnclosingElement();
            long a=positions.getStartPosition(unit,node),b=positions.getEndPosition(unit,node);
            if(a<c.start||b<=a||b>c.end)return;
            String origin="CLASS",uri="",da="",db="",ds="",oa="",ob="",os="";
            TreePath ownerPath=trees.getPath(targetOwner),declarationPath=trees.getPath(variable);
            if(ownerPath!=null)try {
                CompilationUnitTree targetUnit=ownerPath.getCompilationUnit();String text=targetUnit.getSourceFile().getCharContent(true).toString();
                long x=positions.getStartPosition(targetUnit,ownerPath.getLeaf()),z=positions.getEndPosition(targetUnit,ownerPath.getLeaf());
                if(x<0||z<=x||z>text.length())return;
                origin="SOURCE_UNPOSITIONED";uri=targetUnit.getSourceFile().toUri().toString();oa=Long.toString(x);ob=Long.toString(z);os=text.substring((int)x,(int)z);
                if(declarationPath!=null&&declarationPath.getCompilationUnit()==targetUnit) {
                    x=positions.getStartPosition(targetUnit,declarationPath.getLeaf());z=positions.getEndPosition(targetUnit,declarationPath.getLeaf());
                    if(x>=0&&z>x&&z<=text.length()){origin="SOURCE_DECLARED";da=Long.toString(x);db=Long.toString(z);ds=text.substring((int)x,(int)z);}
                }
            }catch(IOException error){throw new java.io.UncheckedIOException(error);}
            Tree receiver=node instanceof MemberSelectTree?((MemberSelectTree)node).getExpression():null;
            String role="IMPLICIT",ra="",rb="",rs="",receiverType="<none>";
            if(receiver!=null) {
                TreePath receiverPath=new TreePath(getCurrentPath(),receiver);Element selected=trees.getElement(receiverPath);
                boolean isSuper=receiver instanceof IdentifierTree&&((IdentifierTree)receiver).getName().contentEquals("super")
                    ||receiver instanceof MemberSelectTree&&((MemberSelectTree)receiver).getIdentifier().contentEquals("super");
                role=isSuper?"SUPER":selected instanceof TypeElement?"TYPE":selected instanceof PackageElement?"PACKAGE":"VALUE";
                long x=positions.getStartPosition(unit,receiver),z=positions.getEndPosition(unit,receiver);
                if(x<a||z<=x||z>b)return;ra=Long.toString(x);rb=Long.toString(z);rs=source.substring((int)x,(int)z);
                receiverType=describeTypeSelection(trees.getTypeMirror(receiverPath));
            }
            Object constant=variable.getConstantValue();String constantKind=constant==null?"NONE":constant instanceof String?"STRING":jvmTypeDescriptor(variable.asType());
            TypeMirror useType=trees.getTypeMirror(getCurrentPath());
            // A declared-storage view is weaker than the attributed expression
            // type. It grants no consumer cast, call adaptation or assignment.
            boolean storageAssignable=types.isAssignable(useType,variable.asType());
            boolean storageSameErasure=types.isSameType(types.erasure(useType),types.erasure(variable.asType()));
            record("EXECUTABLE_FIELD_V1",unit.getSourceFile().toUri().toString(),c.kind,Long.toString(c.start),Long.toString(c.end),source.substring((int)c.start,(int)c.end),c.name,
                Long.toString(c.ownerStart),Long.toString(c.ownerEnd),source.substring((int)c.ownerStart,(int)c.ownerEnd),elements.getBinaryName(c.owner).toString(),
                receiver==null?"NAME":"FIELD",Long.toString(a),Long.toString(b),source.substring((int)a,(int)b),variable.getSimpleName().toString(),
                elements.getBinaryName(targetOwner).toString(),targetOwner.getQualifiedName().toString(),elements.getModuleOf(targetOwner).getQualifiedName().toString(),origin,
                jvmTypeDescriptor(variable.asType()),describeTypeSelection(variable.asType()),describeTypeSelection(useType),jvmTypeDescriptor(useType),modifiers(variable),variable.getKind().toString(),
                uri,da,db,ds,oa,ob,os,role,ra,rb,rs,constantKind,constantPayload(constant),
                elements.getPackageOf(c.owner).getQualifiedName().toString(),elements.getModuleOf(c.owner).getQualifiedName().toString(),nestHost(c.owner),nestHost(targetOwner),targetOwner.getNestingKind().name(),
                "DECLARED_FIELD_ERASURE_ATTRIBUTED_USE_V1",receiverType,
                Boolean.toString(storageAssignable),Boolean.toString(storageSameErasure),
                storageAssignable&&storageSameErasure?"DECLARED_STORAGE_VIEW":"NO_DECLARED_STORAGE_VIEW");
        }
        String conditionalGraph(TypeMirror type) {
            return type.getKind()==TypeKind.NULL?"NULL":describeTypeSelection(type);
        }
        String conditionalDescriptor(TypeMirror type) {
            try { return jvmTypeDescriptor(type); }
            catch(IllegalStateException unsupported) { return ""; }
        }
        void emitExecutableConditional(ConditionalExpressionTree node) {
            ExecutableContext c=executableContext(node);if(c==null)return;
            Tree[] nodes={node,node.getCondition(),node.getTrueExpression(),node.getFalseExpression()};
            long[] starts=new long[4],ends=new long[4];
            for(int i=0;i<nodes.length;i++) {
                starts[i]=positions.getStartPosition(unit,nodes[i]);ends[i]=positions.getEndPosition(unit,nodes[i]);
                if(starts[i]<c.start||ends[i]<=starts[i]||ends[i]>c.end)return;
                if(i>0&&(starts[i]<starts[0]||ends[i]>ends[0]))return;
            }
            TypeMirror condition=trees.getTypeMirror(new TreePath(getCurrentPath(),node.getCondition()));
            TypeMirror result=trees.getTypeMirror(getCurrentPath());
            TypeMirror yes=trees.getTypeMirror(new TreePath(getCurrentPath(),node.getTrueExpression()));
            TypeMirror no=trees.getTypeMirror(new TreePath(getCurrentPath(),node.getFalseExpression()));
            TypeMirror booleanType=types.getPrimitiveType(TypeKind.BOOLEAN);
            String mode="UNSUPPORTED",bo="",bm="",bn="",bd="",proof="",frontier="";
            if(condition.getKind()==TypeKind.BOOLEAN)mode="BOOLEAN_IDENTITY";
            else {
                String conversion=argumentConversion(0,condition,booleanType);
                if(conversion!=null) {
                    String[] parts=conversion.split("\t",-1);
                    if(parts.length==9&&parts[1].equals("UNBOX")&&parts[3].equals("Z")
                        &&parts[4].equals("java.lang.Boolean")&&parts[5].equals("java.base")
                        &&parts[6].equals("booleanValue")&&parts[7].equals("()Z")) {
                        mode="BOOLEAN_UNBOX";bo=parts[4];bm=parts[5];bn=parts[6];bd=parts[7];proof="JDK_LANGUAGE_UNBOX_V1";
                    }
                }
                if(mode.equals("UNSUPPORTED"))frontier="unsupported conditional condition conversion";
            }
            // These are actual attributed expression types, never the enclosing
            // destination's requested Java type. Integer/Long numeric conditionals
            // therefore retain primitive LONG even in an Object assignment.
            record("EXECUTABLE_CONDITIONAL_V1",unit.getSourceFile().toUri().toString(),c.kind,Long.toString(c.start),Long.toString(c.end),source.substring((int)c.start,(int)c.end),c.name,
                Long.toString(c.ownerStart),Long.toString(c.ownerEnd),source.substring((int)c.ownerStart,(int)c.ownerEnd),elements.getBinaryName(c.owner).toString(),
                Long.toString(starts[0]),Long.toString(ends[0]),source.substring((int)starts[0],(int)ends[0]),
                Long.toString(starts[1]),Long.toString(ends[1]),source.substring((int)starts[1],(int)ends[1]),
                Long.toString(starts[2]),Long.toString(ends[2]),source.substring((int)starts[2],(int)ends[2]),
                Long.toString(starts[3]),Long.toString(ends[3]),source.substring((int)starts[3],(int)ends[3]),
                condition.getKind().name(),conditionalGraph(condition),conditionalDescriptor(condition),
                result.getKind().name(),conditionalGraph(result),conditionalDescriptor(result),
                yes.getKind().name(),conditionalGraph(yes),conditionalDescriptor(yes),
                no.getKind().name(),conditionalGraph(no),conditionalDescriptor(no),
                Boolean.toString(types.isAssignable(condition,booleanType)),Boolean.toString(types.isAssignable(yes,result)),Boolean.toString(types.isAssignable(no,result)),
                mode,bo,bm,bn,bd,proof,"JAVAC_ATTRIBUTED_CONDITIONAL_TYPES_V1",frontier);
        }
        void emitExecutableClassLiteral(MemberSelectTree literal) {
            ExecutableContext c=executableContext(literal);if(c==null)return;
            Tree written=literal.getExpression();TreePath p=TreePath.getPath(unit,written);if(p==null)return;
            long a=positions.getStartPosition(unit,literal),b=positions.getEndPosition(unit,literal);
            long wa=positions.getStartPosition(unit,written),wb=positions.getEndPosition(unit,written);
            if(a<c.start||b<=a||b>c.end||wa<a||wb<=wa||wb>b)return;
            TypeMirror type=trees.getTypeMirror(p);Element selected=trees.getElement(p);
            record("EXECUTABLE_TYPE_V1",unit.getSourceFile().toUri().toString(),c.kind,Long.toString(c.start),Long.toString(c.end),source.substring((int)c.start,(int)c.end),c.name,
                Long.toString(c.ownerStart),Long.toString(c.ownerEnd),source.substring((int)c.ownerStart,(int)c.ownerEnd),elements.getBinaryName(c.owner).toString(),"CLASS_LITERAL",
                Long.toString(a),Long.toString(b),source.substring((int)a,(int)b),Long.toString(wa),Long.toString(wb),source.substring((int)wa,(int)wb),
                describeTypeSelection(type),selected==null?"":owner(selected),selected==null?"":selected.getKind().toString(),"WRITTEN",jvmTypeDescriptor(type));
        }
        boolean unrepresentedOperatorOwner(TypeElement owner) {
            for(Element element=owner;element!=null;element=element.getEnclosingElement()) {
                if(element instanceof TypeElement) {
                    NestingKind nesting=((TypeElement)element).getNestingKind();
                    if(nesting==NestingKind.LOCAL||nesting==NestingKind.ANONYMOUS)return true;
                }
            }
            return false;
        }
        String explicitReferenceTarget(TypeMirror mirror) {
            TypeMirror erased=types.erasure(mirror),component=erased;int depth=0;
            while(component.getKind()==TypeKind.ARRAY){depth++;component=((ArrayType)component).getComponentType();}
            String binary="",canonical="",module="",origin="PRIMITIVE",nesting="",enclosing="",publicFlag="false",uri="",start="",end="",text="";
            if(component instanceof DeclaredType){
                TypeElement type=(TypeElement)((DeclaredType)component).asElement();
                if(unrepresentedOperatorOwner(type))
                    throw new IllegalArgumentException("local/anonymous explicit target requires original declaration transport");
                binary=elements.getBinaryName(type).toString();canonical=type.getQualifiedName().toString();
                module=elements.getModuleOf(type).getQualifiedName().toString();nesting=type.getNestingKind().name();
                enclosing=type.getEnclosingElement() instanceof TypeElement?elements.getBinaryName((TypeElement)type.getEnclosingElement()).toString():"";
                publicFlag=Boolean.toString(type.getModifiers().contains(Modifier.PUBLIC));origin="CLASS";
                TreePath declaration=trees.getPath(type);
                if(declaration!=null){origin="SOURCE";CompilationUnitTree u=declaration.getCompilationUnit();
                    long a=positions.getStartPosition(u,declaration.getLeaf()),b=positions.getEndPosition(u,declaration.getLeaf());
                    try{String raw=u.getSourceFile().getCharContent(true).toString();
                        if(a<0||b<=a||b>raw.length())throw new IllegalArgumentException("unpositioned explicit target");
                        uri=u.getSourceFile().toUri().toString();start=Long.toString(a);end=Long.toString(b);text=raw.substring((int)a,(int)b);
                    }catch(IOException e){throw new java.io.UncheckedIOException(e);}
                }
            }else if(!component.getKind().isPrimitive()||depth==0)throw new IllegalArgumentException("nonreference explicit target");
            StringJoiner row=new StringJoiner("\t");row.add("ERASED_TARGET_V2");
            for(String field:List.of(jvmTypeDescriptor(erased),binary,canonical,module,origin,nesting,enclosing,Integer.toString(depth),publicFlag,uri,start,end,text))
                row.add(Base64.getEncoder().encodeToString(field.getBytes(StandardCharsets.UTF_8)));
            return row.toString();
        }
        List<String[]> catchSelections;
        @Override public Void visitCatch(CatchTree node,Void value) {
            if(catchSelections!=null)emitCatchSelection(node);
            return super.visitCatch(node,value);
        }
        void emitCatchSelection(CatchTree node) {
            ExecutableContext c=executableContext(node);if(c==null)return;
            VariableTree variable=node.getParameter();Tree written=variable.getType();Tree body=node.getBlock();
            long a=positions.getStartPosition(unit,node),b=positions.getEndPosition(unit,node);
            long pa=positions.getStartPosition(unit,variable),pb=positions.getEndPosition(unit,variable);
            long ba=positions.getStartPosition(unit,body),bb=positions.getEndPosition(unit,body);
            if(a<c.start||b<=a||b>c.end||pa<a||pb<=pa||pb>b||ba<a||bb<=ba||bb>b)return;
            TreePath vp=TreePath.getPath(unit,variable);Element parameter=vp==null?null:trees.getElement(vp);
            String graph="",full="",desc="",targets="",writtenParts="",allThrowable="false",status="UNSUPPORTED",reason="catch parameter unavailable";
            if(parameter!=null){full=describeTypeSelection(parameter.asType());}
            try {
                if(unrepresentedOperatorOwner(c.owner))throw new IllegalArgumentException("unrepresented catch caller");
                if(source.substring((int)pa,(int)pb).contains("\\u"))throw new IllegalArgumentException("unicode-escaped catch parameter spelling requires explicit original name transport");
                if(!(parameter instanceof VariableElement)||parameter.getKind()!=ElementKind.EXCEPTION_PARAMETER)throw new IllegalArgumentException("not an exception parameter");
                TypeMirror erased=types.erasure(parameter.asType());graph=describeTypeSelection(erased);desc=jvmTypeDescriptor(erased);
                List<? extends Tree> alternatives=written instanceof UnionTypeTree?((UnionTypeTree)written).getTypeAlternatives():List.of(written);
                StringJoiner ts=new StringJoiner("\n"),ws=new StringJoiner("\n");
                TypeElement throwable=elements.getTypeElement("java.lang.Throwable");
                if(throwable==null||!elements.getModuleOf(throwable).getQualifiedName().contentEquals("java.base"))throw new IllegalArgumentException("bootstrap Throwable unavailable");
                for(Tree alternative:alternatives){
                    TreePath tp=TreePath.getPath(unit,alternative);TypeMirror actual=tp==null?null:trees.getTypeMirror(tp);
                    if(actual==null||actual.getKind()!=TypeKind.DECLARED||!types.isSubtype(actual,throwable.asType()))throw new IllegalArgumentException("catch alternative is not an attributed Throwable subtype");
                    long x=positions.getStartPosition(unit,alternative),y=positions.getEndPosition(unit,alternative);
                    if(x<pa||y<=x||y>pb)throw new IllegalArgumentException("catch alternative span unavailable");
                    ts.add(explicitReferenceTarget(actual));
                    ws.add(Functionals.tuple(Long.toString(x),Long.toString(y),source.substring((int)x,(int)y)));
                }
                if(alternatives.isEmpty())throw new IllegalArgumentException("empty catch alternatives");
                targets=ts.toString();writtenParts=ws.toString();allThrowable="true";status="POSITIVE";reason="";
            }catch(IllegalArgumentException unsupported){reason=unsupported.getMessage()==null?unsupported.getClass().getName():unsupported.getMessage();targets="";writtenParts="";}
            catchSelections.add(new String[]{unit.getSourceFile().toUri().toString(),c.kind,Long.toString(c.start),Long.toString(c.end),source.substring((int)c.start,(int)c.end),c.name,
                Long.toString(c.ownerStart),Long.toString(c.ownerEnd),source.substring((int)c.ownerStart,(int)c.ownerEnd),elements.getBinaryName(c.owner).toString(),
                Long.toString(a),Long.toString(b),source.substring((int)a,(int)b),Long.toString(pa),Long.toString(pb),source.substring((int)pa,(int)pb),Long.toString(ba),Long.toString(bb),source.substring((int)ba,(int)bb),
                variable.getName().toString(),parameter==null?"":parameter.getKind().name(),graph,desc,targets,writtenParts,allThrowable,status,reason,"PUBLIC_JAVAC_CATCH_THROWABLE_V1",full});
        }
        void emitTypeOperation(Tree whole,ExpressionTree operand,Tree written,String kind,boolean pattern) {
            if(explicitTypeOperations==null)return;
            ExecutableContext c=executableContext(whole);if(c==null)return;
            long a=positions.getStartPosition(unit,whole),b=positions.getEndPosition(unit,whole);
            long oa=positions.getStartPosition(unit,operand),ob=positions.getEndPosition(unit,operand);
            long wa=positions.getStartPosition(unit,written),wb=positions.getEndPosition(unit,written);
            if(a<c.start||b<=a||b>c.end||oa<a||ob<=oa||ob>b||wa<a||wb<=wa||wb>b)return;
            TreePath tp=TreePath.getPath(unit,written),op=TreePath.getPath(unit,operand);if(tp==null||op==null)return;
            TypeMirror target=trees.getTypeMirror(tp),actual=trees.getTypeMirror(op);Element selected=trees.getElement(tp);
            String targetGraph=describeTypeSelection(target),operandGraph=describeTypeSelection(actual),targetDesc="",operandDesc="";
            String reference="",completion="UNSUPPORTED",frontier="unsupported explicit type operation";
            String binderKind="",ba="",bb="",bt="",name="",ordinal="",bounds="",boundDescs="",binderKey="",identityProof="";
            try {
                targetDesc=jvmTypeDescriptor(target);operandDesc=jvmTypeDescriptor(actual);
                if(unrepresentedOperatorOwner(c.owner))
                    throw new IllegalArgumentException("local/anonymous operator caller requires original body transport");
                boolean actualReference=Set.of(TypeKind.DECLARED,TypeKind.ARRAY,TypeKind.TYPEVAR,TypeKind.NULL).contains(actual.getKind());
                if(selected instanceof TypeParameterElement){
                    TypeParameterElement parameter=(TypeParameterElement)selected;Element generic=parameter.getGenericElement();TreePath gp=trees.getPath(generic);
                    if(gp==null||gp.getCompilationUnit()!=unit)throw new IllegalArgumentException("unowned type parameter");
                    long x=positions.getStartPosition(unit,gp.getLeaf()),y=positions.getEndPosition(unit,gp.getLeaf());
                    if(x<0||y<=x||x>c.start||y<c.end)throw new IllegalArgumentException("type parameter not lexical");
                    binderKind=generic instanceof TypeElement?"CLASS":generic.getKind()==ElementKind.CONSTRUCTOR?"CONSTRUCTOR":"METHOD";
                    ba=Long.toString(x);bb=Long.toString(y);bt=source.substring((int)x,(int)y);name=parameter.getSimpleName().toString();binderKey=owner(generic);
                    List<? extends TypeParameterElement> parameters=generic instanceof TypeElement?((TypeElement)generic).getTypeParameters():((ExecutableElement)generic).getTypeParameters();
                    ordinal=Integer.toString(parameters.indexOf(parameter));StringJoiner graphs=new StringJoiner("\n"),descs=new StringJoiner("\n");
                    for(TypeMirror bound:parameter.getBounds()){graphs.add(describeTypeSelection(bound));descs.add(jvmTypeDescriptor(bound));}
                    bounds=graphs.toString();boundDescs=descs.toString();
                    TypeElement object=elements.getTypeElement("java.lang.Object");
                    if(kind.equals("CAST")&&actualReference&&parameter.getBounds().size()==1
                        &&elements.getModuleOf(object).getQualifiedName().contentEquals("java.base")
                        &&types.isSameType(parameter.getBounds().get(0),object.asType())){
                        completion="OBJECT_IDENTITY";frontier="";identityProof="SINGLE_JAVA_BASE_OBJECT_BOUND_V1";
                    }else frontier="type-variable runtime bounds unsupported";
                }else if((target.getKind()==TypeKind.DECLARED||target.getKind()==TypeKind.ARRAY)&&actualReference&&!pattern){
                    TypeMirror leaf=target;while(leaf.getKind()==TypeKind.ARRAY)leaf=((ArrayType)leaf).getComponentType();
                    if(leaf.getKind()==TypeKind.TYPEVAR)throw new IllegalArgumentException("generic-array erasure requires separate target proof");
                    TypeElement object=elements.getTypeElement("java.lang.Object");
                    if(kind.equals("CAST")&&types.isSameType(target,object.asType())&&elements.getModuleOf(object).getQualifiedName().contentEquals("java.base")){
                        completion="OBJECT_IDENTITY";frontier="";identityProof="JAVA_BASE_OBJECT_TARGET_V1";
                    }else{reference=explicitReferenceTarget(target);completion=kind.equals("CAST")?"REFERENCE_CAST":"INSTANCEOF";frontier="";}
                }else if(pattern)frontier="pattern binding requires separate scope proof";
                else frontier="primitive, intersection or boxing/unboxing type operation unsupported";
            }catch(RuntimeException unsupported){completion="UNSUPPORTED";reference="";frontier=unsupported.getMessage()==null?unsupported.getClass().getName():unsupported.getMessage();}
            explicitTypeOperations.add(new String[]{unit.getSourceFile().toUri().toString(),c.kind,Long.toString(c.start),Long.toString(c.end),source.substring((int)c.start,(int)c.end),c.name,
                Long.toString(c.ownerStart),Long.toString(c.ownerEnd),source.substring((int)c.ownerStart,(int)c.ownerEnd),elements.getBinaryName(c.owner).toString(),kind,
                Long.toString(a),Long.toString(b),source.substring((int)a,(int)b),Long.toString(oa),Long.toString(ob),source.substring((int)oa,(int)ob),Long.toString(wa),Long.toString(wb),source.substring((int)wa,(int)wb),
                target.getKind().name(),targetGraph,targetDesc,actual.getKind().name(),operandGraph,operandDesc,selected==null?"":owner(selected),selected==null?"":selected.getKind().name(),reference,
                binderKind,ba,bb,bt,name,ordinal,bounds,boundDescs,completion,frontier,"PUBLIC_JAVAC_EXPLICIT_TYPE_OPERATION_V1",Boolean.toString(pattern),binderKey,identityProof});
        }
        // Shared lexical context. Fields and initializer blocks are not fake
        // methods; generated default constructors remain without a source ID.
        boolean exactBootstrapType(TypeMirror mirror,String name) {
            TypeElement bootstrap=elements.getTypeElement(name);
            if(bootstrap==null||trees.getPath(bootstrap)!=null)return false;
            ModuleElement module=elements.getModuleOf(bootstrap);
            return module!=null&&module.getQualifiedName().contentEquals("java.base")
                &&types.isSameType(types.erasure(mirror),types.erasure(bootstrap.asType()));
        }
        boolean compilerArrayCloneWithoutExecutableOwner(Tree node,ExecutableElement target,TypeElement targetOwner) {
            if(!(node instanceof MethodInvocationTree)||elements.getModuleOf(targetOwner)!=null
                ||trees.getPath(targetOwner)!=null||trees.getPath(target)!=null
                ||targetOwner.getKind()!=ElementKind.CLASS||targetOwner.getNestingKind()!=NestingKind.MEMBER
                ||!targetOwner.getSimpleName().contentEquals("Array")
                ||!target.getSimpleName().contentEquals("clone")||!target.getParameters().isEmpty()
                ||!target.getTypeParameters().isEmpty()||target.isVarArgs()
                ||!target.getModifiers().contains(Modifier.PUBLIC)||target.getModifiers().contains(Modifier.STATIC)
                ||!exactBootstrapType(targetOwner.getSuperclass(),"java.lang.Object")
                ||!exactBootstrapType(target.getReturnType(),"java.lang.Object"))return false;
            List<? extends TypeMirror> interfaces=targetOwner.getInterfaces();
            if(interfaces.size()!=2
                ||interfaces.stream().noneMatch(type->exactBootstrapType(type,"java.lang.Cloneable"))
                ||interfaces.stream().noneMatch(type->exactBootstrapType(type,"java.io.Serializable")))return false;
            MethodInvocationTree call=(MethodInvocationTree)node;
            if(!call.getArguments().isEmpty()||!call.getTypeArguments().isEmpty()
                ||!(call.getMethodSelect() instanceof MemberSelectTree))return false;
            MemberSelectTree select=(MemberSelectTree)call.getMethodSelect();
            if(!select.getIdentifier().contentEquals("clone"))return false;
            TypeMirror receiver=trees.getTypeMirror(new TreePath(getCurrentPath(),select.getExpression()));
            TypeMirror result=trees.getTypeMirror(getCurrentPath());
            TypeMirror method=trees.getTypeMirror(new TreePath(getCurrentPath(),select));
            // JDK19 keeps ()Object on the synthetic selected method even
            // though the attributed invocation has the exact array result.
            return receiver!=null&&receiver.getKind()==TypeKind.ARRAY
                &&result!=null&&result.getKind()==TypeKind.ARRAY&&types.isSameType(receiver,result)
                &&method instanceof ExecutableType&&((ExecutableType)method).getParameterTypes().isEmpty()
                &&exactBootstrapType(((ExecutableType)method).getReturnType(),"java.lang.Object");
        }
        void emitExecutableEdge(Tree node,boolean construction) {
            Element selected=trees.getElement(getCurrentPath());
            if(!(selected instanceof ExecutableElement))return;
            ExecutableElement target=(ExecutableElement)selected;
            if(target.getKind()!=(construction?ElementKind.CONSTRUCTOR:ElementKind.METHOD)
                ||!(target.getEnclosingElement() instanceof TypeElement))return;
            ExecutableContext c=executableContext(node);if(c==null)return;
            String contextKind=c.kind,contextName=c.name;TypeElement callerOwner=c.owner,targetOwner=(TypeElement)target.getEnclosingElement();
            long ca=c.start,cb=c.end,oa=c.ownerStart,ob=c.ownerEnd;
            long sa=positions.getStartPosition(unit,node),sb=positions.getEndPosition(unit,node);
            ModuleElement targetModule=elements.getModuleOf(targetOwner);
            if(targetModule==null) {
                if(!construction&&compilerArrayCloneWithoutExecutableOwner(node,target,targetOwner)) {
                    // This is a compiler array intrinsic, not an ordinary
                    // class member executable edge. Keep scanning TYPE,
                    // callable/return operands and the source census below.
                    // In particular do not invent java.base/Object.clone or
                    // replace its erased ()Object descriptor with ()array.
                    record("DIAGNOSTIC","WARNING","java2rust.array.clone.executable-owner-declined",
                        "Compiler array clone has no ordinary executable class owner; TYPE observations retained at "
                        +unit.getSourceFile().toUri()+":"+sa+":"+sb+" "
                        +jvmTypeDescriptor(trees.getTypeMirror(getCurrentPath())));
                    return;
                }
                throw new IllegalArgumentException("unclassified module-null executable owner for "
                    +target.getSimpleName()+" at "+unit.getSourceFile().toUri()+":"+sa+":"+sb);
            }
            String origin="CLASS",uri="",ta="",tb="",slice="",toa="",tob="",typeSlice="";
            TreePath tp=trees.getPath(targetOwner),dp=trees.getPath(target);
            if(tp!=null)try {
                CompilationUnitTree u=tp.getCompilationUnit();String text=u.getSourceFile().getCharContent(true).toString();
                long a=positions.getStartPosition(u,tp.getLeaf()),b=positions.getEndPosition(u,tp.getLeaf());
                if(a<0||b<=a||b>text.length())return;
                uri=u.getSourceFile().toUri().toString();toa=Long.toString(a);tob=Long.toString(b);typeSlice=text.substring((int)a,(int)b);
                origin="SOURCE_UNPOSITIONED";
                if(construction && targetOwner.getKind()==ElementKind.CLASS && targetOwner.getNestingKind()!=NestingKind.ANONYMOUS) {
                    boolean explicit=false;
                    for(Tree member:((ClassTree)tp.getLeaf()).getMembers())if(member instanceof MethodTree && ((MethodTree)member).getReturnType()==null) {
                        long x=positions.getStartPosition(u,member),y=positions.getEndPosition(u,member);explicit|=x>=0&&y>x;
                    }
                    if(!explicit)origin="SOURCE_IMPLICIT_DEFAULT";
                }
                if(dp!=null) {a=positions.getStartPosition(u,dp.getLeaf());b=positions.getEndPosition(u,dp.getLeaf());
                    if(a>=0&&b>a&&b<=text.length()){origin="SOURCE_DECLARED";ta=Long.toString(a);tb=Long.toString(b);slice=text.substring((int)a,(int)b);}}
            }catch(IOException e){throw new java.io.UncheckedIOException(e);}
            Tree receiver=null;String receiverRole="NONE",mode="CONSTRUCTOR",instantiation="DECLARED_ONLY";
            ExecutableType instantiated=(ExecutableType)target.asType();
            List<? extends ExpressionTree> args;
            if(construction) {NewClassTree n=(NewClassTree)node;receiver=n.getEnclosingExpression();args=n.getArguments();
                TypeMirror allocated=trees.getTypeMirror(getCurrentPath());
                boolean ordinaryOwner=targetOwner.getKind()==ElementKind.CLASS
                    &&(targetOwner.getNestingKind()==NestingKind.TOP_LEVEL
                        ||targetOwner.getNestingKind()==NestingKind.MEMBER&&targetOwner.getModifiers().contains(Modifier.STATIC));
                if(jvmExecutableProfile&&n.getClassBody()==null&&receiver==null&&ordinaryOwner
                    &&!unrepresentedOperatorOwner(targetOwner)&&target.getTypeParameters().isEmpty()
                    &&allocated instanceof DeclaredType&&((DeclaredType)allocated).asElement().equals(targetOwner)) {
                    TypeMirror member=types.asMemberOf((DeclaredType)allocated,target);
                    if(member instanceof ExecutableType){instantiated=(ExecutableType)member;instantiation="OWNER_MEMBER_EXECUTABLE_V1";}
                }
            }
            else {
                MethodInvocationTree n=(MethodInvocationTree)node;args=n.getArguments();Tree select=n.getMethodSelect();
                if(select instanceof MemberSelectTree)receiver=((MemberSelectTree)select).getExpression();
                TypeMirror selectedType=trees.getTypeMirror(new TreePath(getCurrentPath(),select));
                if(selectedType instanceof ExecutableType){instantiated=(ExecutableType)selectedType;instantiation="SELECT_EXECUTABLE";}
                mode=target.getModifiers().contains(Modifier.STATIC)?"STATIC":targetOwner.getKind().isInterface()?"INTERFACE":"VIRTUAL";
            }
            String ra="",rb="",rs="";
            if(receiver!=null) {
                TreePath rp=new TreePath(getCurrentPath(),receiver);
                Element re=trees.getElement(rp);
                boolean isSuper=receiver instanceof IdentifierTree && ((IdentifierTree)receiver).getName().contentEquals("super")
                    ||receiver instanceof MemberSelectTree && ((MemberSelectTree)receiver).getIdentifier().contentEquals("super");
                receiverRole=isSuper?"SUPER":re instanceof TypeElement?"TYPE":"EXPR";
                if(isSuper&&!construction&&!target.getModifiers().contains(Modifier.STATIC))mode="SPECIAL";
                long a=positions.getStartPosition(unit,receiver),b=positions.getEndPosition(unit,receiver);
                if(a<sa||b<=a||b>sb)return;ra=Long.toString(a);rb=Long.toString(b);rs=source.substring((int)a,(int)b);
            }
            if(!construction&&target.getModifiers().contains(Modifier.PRIVATE)&&!target.getModifiers().contains(Modifier.STATIC))mode="SPECIAL";
            List<String> argumentTypes=new ArrayList<>();
            for(ExpressionTree arg:args)argumentTypes.add(jvmTypeDescriptor(trees.getTypeMirror(new TreePath(getCurrentPath(),arg))));
            record("EXECUTABLE_EDGE_V1",unit.getSourceFile().toUri().toString(),contextKind,
                Long.toString(ca),Long.toString(cb),source.substring((int)ca,(int)cb),contextName,
                Long.toString(oa),Long.toString(ob),source.substring((int)oa,(int)ob),elements.getBinaryName(callerOwner).toString(),
                construction?"NEW":"METHOD",Long.toString(sa),Long.toString(sb),source.substring((int)sa,(int)sb),construction?"<init>":target.getSimpleName().toString(),
                elements.getBinaryName(targetOwner).toString(),targetModule.getQualifiedName().toString(),origin,
                descriptorOf((ExecutableType)types.erasure(target.asType())),modifiers(target),modifiers(targetOwner),uri,ta,tb,slice,toa,tob,typeSlice,
                elements.getPackageOf(callerOwner).getQualifiedName().toString(),elements.getModuleOf(callerOwner).getQualifiedName().toString(),nestHost(callerOwner),nestHost(targetOwner),targetOwner.getNestingKind().name(),
                mode,receiverRole,ra,rb,rs,descriptorOf(instantiated),jvmTypeDescriptor(trees.getTypeMirror(getCurrentPath())),String.join("\n",argumentTypes),Boolean.toString(target.isVarArgs()),"ATTRIBUTED_TYPES_ONLY","DECLARED_ERASURE",instantiation);
            emitExecutableAdaptation(c,node,construction,target,instantiated,instantiation,args);
        }
        boolean primitiveWiden(TypeKind from,TypeKind to) {
            if(from==to)return true;
            switch(from) {
                case BYTE:return to==TypeKind.SHORT||to==TypeKind.INT||to==TypeKind.LONG||to==TypeKind.FLOAT||to==TypeKind.DOUBLE;
                case SHORT:case CHAR:return to==TypeKind.INT||to==TypeKind.LONG||to==TypeKind.FLOAT||to==TypeKind.DOUBLE;
                case INT:return to==TypeKind.LONG||to==TypeKind.FLOAT||to==TypeKind.DOUBLE;
                case LONG:return to==TypeKind.FLOAT||to==TypeKind.DOUBLE;
                case FLOAT:return to==TypeKind.DOUBLE;default:return false;
            }
        }
        ExecutableElement exactConversionMethod(TypeElement boxed,String name,String descriptor,boolean isStatic) {
            if(!elements.getModuleOf(boxed).getQualifiedName().contentEquals("java.base")||trees.getPath(boxed)!=null)return null;
            ExecutableElement found=null;
            for(Element e:boxed.getEnclosedElements())if(e instanceof ExecutableElement&&e.getKind()==ElementKind.METHOD
                &&e.getSimpleName().contentEquals(name)&&e.getModifiers().contains(Modifier.PUBLIC)
                &&e.getModifiers().contains(Modifier.STATIC)==isStatic
                &&descriptorOf((ExecutableType)types.erasure(e.asType())).equals(descriptor)) {
                if(found!=null)return null;found=(ExecutableElement)e;
            }
            return found;
        }
        boolean containsTypeVariable(TypeMirror type) {
            if(type.getKind()==TypeKind.TYPEVAR)return true;
            if(type.getKind()==TypeKind.ARRAY)return containsTypeVariable(((ArrayType)type).getComponentType());
            if(type.getKind()==TypeKind.DECLARED)return ((DeclaredType)type).getTypeArguments().stream().anyMatch(this::containsTypeVariable);
            if(type.getKind()==TypeKind.WILDCARD){WildcardType w=(WildcardType)type;return w.getExtendsBound()!=null&&containsTypeVariable(w.getExtendsBound())||w.getSuperBound()!=null&&containsTypeVariable(w.getSuperBound());}
            return false;
        }
        boolean plainDeclaredReference(TypeMirror type) {
            if(!(type instanceof DeclaredType))return false;DeclaredType d=(DeclaredType)type;
            if(d.getEnclosingType().getKind()!=TypeKind.NONE&&!plainDeclaredReference(d.getEnclosingType()))return false;
            return d.getTypeArguments().stream().allMatch(this::plainDeclaredReference);
        }
        boolean reifiableDeclaredReference(TypeMirror type) {
            if(!(type instanceof DeclaredType))return false;DeclaredType d=(DeclaredType)type;
            if(d.getEnclosingType().getKind()!=TypeKind.NONE&&!reifiableDeclaredReference(d.getEnclosingType()))return false;
            for(TypeMirror argument:d.getTypeArguments()) {
                if(!(argument instanceof WildcardType))return false;WildcardType wildcard=(WildcardType)argument;
                if(wildcard.getSuperBound()!=null)return false;TypeMirror upper=wildcard.getExtendsBound();
                if(upper!=null) {
                    if(!(upper instanceof DeclaredType))return false;TypeElement owner=(TypeElement)((DeclaredType)upper).asElement();
                    if(!((DeclaredType)upper).getTypeArguments().isEmpty()||!elements.getBinaryName(owner).contentEquals("java.lang.Object")
                        ||!elements.getModuleOf(owner).getQualifiedName().contentEquals("java.base")||trees.getPath(owner)!=null)return false;
                }
            }
            return true;
        }
        String argumentConversion(int index,TypeMirror actual,TypeMirror formal) {
            if(!types.isAssignable(actual,formal))return null;
            boolean reifiableView=jvmExecutableProfile&&plainDeclaredReference(actual)&&reifiableDeclaredReference(formal)
                &&!types.isSubtype(actual,formal)&&types.isSubtype(types.erasure(actual),types.erasure(formal));
            // JVM invocation transport admits checked full-type subtyping across
            // erasures; legacy mode retains its original same-erasure tier.
            // Assignability alone also permits unchecked raw conversions.
            if(!types.isSameType(actual,formal)&&formal.getKind()==TypeKind.DECLARED&&!((DeclaredType)formal).getTypeArguments().isEmpty()) {
                boolean nullReference=actual.getKind()==TypeKind.NULL;
                boolean sameHeaderSubtype=!nullReference&&!actual.getKind().isPrimitive()&&!formal.getKind().isPrimitive()
                    &&types.isSubtype(actual,formal)
                    &&(jvmExecutableProfile||types.isSameType(types.erasure(actual),types.erasure(formal)));
                if(!nullReference&&!sameHeaderSubtype&&!reifiableView)return null;
            }
            String source=jvmTypeDescriptor(actual),target=jvmTypeDescriptor(formal),kind="",bo="",bm="",bn="",bd="",boxedDescriptor="";
            if(types.isSameType(actual,formal))kind="IDENTITY";
            else if(actual.getKind()==TypeKind.NULL&&!formal.getKind().isPrimitive())kind="NULL_REFERENCE";
            else if(actual.getKind().isPrimitive()&&formal.getKind().isPrimitive()) {
                if(!primitiveWiden(actual.getKind(),formal.getKind()))return null;kind="PRIMITIVE_WIDEN";
            } else if(!actual.getKind().isPrimitive()&&!formal.getKind().isPrimitive()) {
                if(!types.isSubtype(actual,formal)&&!reifiableView)return null;kind=reifiableView?"REFERENCE_REIFIABLE_VIEW":"REFERENCE_WIDEN";
            } else if(actual.getKind().isPrimitive()) {
                TypeElement boxed=types.boxedClass((PrimitiveType)actual);TypeMirror boxedType=boxed.asType();
                if(!types.isAssignable(boxedType,formal))return null;
                boxedDescriptor=jvmTypeDescriptor(boxedType);bn="valueOf";bd="("+source+")"+boxedDescriptor;
                if(exactConversionMethod(boxed,bn,bd,true)==null)return null;
                kind="BOX";bo=elements.getBinaryName(boxed).toString();bm=elements.getModuleOf(boxed).getQualifiedName().toString();
            } else {
                PrimitiveType unboxed;
                try {unboxed=types.unboxedType(actual);}catch(IllegalArgumentException unsupported){return null;}
                TypeElement boxed=types.boxedClass(unboxed);
                if(!types.isSameType(types.erasure(actual),types.erasure(boxed.asType()))||!primitiveWiden(unboxed.getKind(),formal.getKind()))return null;
                switch(unboxed.getKind()) {
                    case BOOLEAN:bn="booleanValue";break;case BYTE:bn="byteValue";break;case CHAR:bn="charValue";break;
                    case SHORT:bn="shortValue";break;case INT:bn="intValue";break;case LONG:bn="longValue";break;
                    case FLOAT:bn="floatValue";break;case DOUBLE:bn="doubleValue";break;default:return null;
                }
                boxedDescriptor=jvmTypeDescriptor(boxed.asType());bd="()"+jvmTypeDescriptor(unboxed);
                if(exactConversionMethod(boxed,bn,bd,false)==null)return null;
                kind=unboxed.getKind()==formal.getKind()?"UNBOX":"UNBOX_WIDEN";
                bo=elements.getBinaryName(boxed).toString();bm=elements.getModuleOf(boxed).getQualifiedName().toString();
            }
            String conversion=String.join("\t",Integer.toString(index),kind,source,target,bo,bm,bn,bd,boxedDescriptor);
            return reifiableView?conversion+"\t"+describeTypeSelection(actual)+"\t"+describeTypeSelection(formal)+"\tJLS_ASSIGNABLE_REIFIABLE_ERASED_VIEW_V1":conversion;
        }
        void emitExecutableAdaptation(ExecutableContext c,Tree node,boolean construction,ExecutableElement selected,
                ExecutableType instantiated,String instantiation,List<? extends ExpressionTree> args) {
            List<? extends TypeMirror> formals=instantiated.getParameterTypes();List<TypeMirror> actuals=new ArrayList<>();
            for(ExpressionTree a:args)actuals.add(trees.getTypeMirror(new TreePath(getCurrentPath(),a)));
            String mode="FIXED",array="",component="",frontier="";int fixed=formals.size();TypeMirror tail=null;
            if(construction&&(!selected.getTypeParameters().isEmpty()
                ||!instantiation.equals("OWNER_MEMBER_EXECUTABLE_V1")&&formals.stream().anyMatch(this::containsTypeVariable)))frontier="constructor instantiation unavailable";
            if(selected.isVarArgs()) {
                if(formals.isEmpty()||formals.get(formals.size()-1).getKind()!=TypeKind.ARRAY)frontier="attributed varargs formal is not array";
                else if(actuals.size()!=formals.size()||!types.isAssignable(actuals.get(actuals.size()-1),formals.get(formals.size()-1))) {
                    mode="EXPANDED";fixed=formals.size()-1;tail=((ArrayType)formals.get(fixed)).getComponentType();
                    array=jvmTypeDescriptor(formals.get(fixed));component=jvmTypeDescriptor(tail);
                }
            }
            if(mode.equals("FIXED")&&actuals.size()!=formals.size()||mode.equals("EXPANDED")&&actuals.size()<fixed)frontier="attributed argument arity unsupported";
            List<String> conversions=new ArrayList<>();
            if(frontier.isEmpty())for(int i=0;i<actuals.size();i++) {
                TypeMirror formal=i<fixed?formals.get(i):tail;
                String conversion=argumentConversion(i,actuals.get(i),formal);
                if(conversion==null){frontier="unsupported invocation conversion at argument "+i;break;}
                conversions.add(conversion);
            }
            long a=positions.getStartPosition(unit,node),b=positions.getEndPosition(unit,node);
            TypeElement owner=(TypeElement)selected.getEnclosingElement();
            List<String> adaptationRow=new ArrayList<>(List.of(unit.getSourceFile().toUri().toString(),c.kind,Long.toString(c.start),Long.toString(c.end),source.substring((int)c.start,(int)c.end),c.name,
                Long.toString(c.ownerStart),Long.toString(c.ownerEnd),source.substring((int)c.ownerStart,(int)c.ownerEnd),elements.getBinaryName(c.owner).toString(),construction?"NEW":"METHOD",
                Long.toString(a),Long.toString(b),source.substring((int)a,(int)b),construction?"<init>":selected.getSimpleName().toString(),elements.getBinaryName(owner).toString(),elements.getModuleOf(owner).getQualifiedName().toString(),
                descriptorOf((ExecutableType)types.erasure(selected.asType())),descriptorOf(instantiated),jvmTypeDescriptor(trees.getTypeMirror(getCurrentPath())),
                frontier.isEmpty()?mode:"UNSUPPORTED",Integer.toString(fixed),array,component,Integer.toString(actuals.size()),"JLS_ATTRIBUTED_APPLICABILITY_V1",frontier,String.join("\n",conversions)));
            if(jvmExecutableProfile)adaptationRow.add(instantiation);
            record("EXECUTABLE_ADAPTATION_V1",adaptationRow.toArray(new String[0]));
        }
        String initializerOwner(VariableElement declaration) {
            TreePath path=trees.getPath(declaration);
            if(path==null || path.getCompilationUnit()!=unit || trees.getElement(path)!=declaration)
                throw new IllegalStateException("local declaration has no current original path");
            TypeElement declaringClass=null;
            for(Element e=declaration.getEnclosingElement();e!=null;e=e.getEnclosingElement())
                if(e instanceof TypeElement){declaringClass=(TypeElement)e;break;}
            for(TreePath cursor=path;cursor!=null;cursor=cursor.getParentPath()) {
                Tree member=cursor.getLeaf();
                if(member instanceof MethodTree) return null; // actual method/constructor lexical scope
                TreePath parent=cursor.getParentPath();
                if(parent!=null && parent.getLeaf() instanceof ClassTree) {
                    String kind;
                    if(member instanceof BlockTree) kind=((BlockTree)member).isStatic()?"STATIC_BLOCK":"INSTANCE_BLOCK";
                    else if(member instanceof VariableTree && ((VariableTree)member).getInitializer()!=null) {
                        Tree initializer=((VariableTree)member).getInitializer();
                        boolean inside=false;
                        for(TreePath nested=path;nested!=cursor;nested=nested.getParentPath()) {
                            if(nested==null)throw new IllegalStateException("initializer path disconnected");
                            if(nested.getLeaf()==initializer)inside=true;
                        }
                        if(!inside)throw new IllegalStateException("local is not within field initializer");
                        Element field=trees.getElement(cursor);
                        if(!(field instanceof VariableElement) || (field.getKind()!=ElementKind.FIELD && field.getKind()!=ElementKind.ENUM_CONSTANT)
                                || !field.getEnclosingElement().equals(declaringClass))
                            throw new IllegalStateException("initializer is not a current field of its declaring class");
                        kind=field.getModifiers().contains(Modifier.STATIC)?"STATIC_FIELD":"INSTANCE_FIELD";
                    } else return null; // do not cross a nested source class boundary
                    Element selectedClass=trees.getElement(parent);
                    if(!(selectedClass instanceof TypeElement) || !selectedClass.equals(declaringClass))
                        throw new IllegalStateException("initializer declaring class mismatch");
                    long start=positions.getStartPosition(unit,member),end=positions.getEndPosition(unit,member);
                    long classStart=positions.getStartPosition(unit,parent.getLeaf()),classEnd=positions.getEndPosition(unit,parent.getLeaf());
                    if(start<classStart || end<=start || end>classEnd || classEnd>source.length())
                        throw new IllegalStateException("initializer original span unavailable");
                    int ordinal=0;boolean found=false;
                    for(Tree candidate:((ClassTree)parent.getLeaf()).getMembers()) {
                        long a=positions.getStartPosition(unit,candidate),b=positions.getEndPosition(unit,candidate);
                        if(a<classStart || b<=a || b>classEnd)continue; // original source members only
                        if(candidate==member){found=true;break;}ordinal++;
                    }
                    if(!found)throw new IllegalStateException("initializer not an original class member");
                    String uri=Base64.getEncoder().encodeToString(unit.getSourceFile().toUri().toString().getBytes(StandardCharsets.UTF_8));
                    return elements.getBinaryName((TypeElement)selectedClass)+"#INITIALIZER_V1["+kind+";uri64="+uri+";utf16="+start+":"+end+";member="+ordinal+"]";
                }
                if(member instanceof ClassTree)return null;
            }
            throw new IllegalStateException("local declaration lexical scope unavailable");
        }
        String owner(Element element) {
            if (element == null) return "<none>";
            if (element instanceof TypeElement) return elements.getBinaryName((TypeElement)element).toString();
            if (element instanceof PackageElement) return ((PackageElement)element).getQualifiedName().toString();
            if(element instanceof VariableElement && Set.of(ElementKind.LOCAL_VARIABLE,ElementKind.RESOURCE_VARIABLE,ElementKind.EXCEPTION_PARAMETER,ElementKind.PARAMETER,ElementKind.BINDING_VARIABLE).contains(element.getKind())) {
                String initializer=initializerOwner((VariableElement)element);
                if(initializer!=null)return initializer+"#"+element.getKind()+":"+element.getSimpleName();
            }
            if (element instanceof ExecutableElement) {
                if((element.getKind()!=ElementKind.METHOD && element.getKind()!=ElementKind.CONSTRUCTOR) || element.asType()==null)
                    throw new IllegalStateException("executable is not an original callable or anchored initializer: "+element.getKind());
                return owner(element.getEnclosingElement())+"#"+element.getSimpleName()+types.erasure(element.asType());
            }
            return owner(element.getEnclosingElement())+"#"+element.getKind()+":"+element.getSimpleName();
        }
        String describe(TypeMirror type) {
            if (type == null) return "<none>";
            if (type.getKind()==TypeKind.ERROR) return "ERROR["+type+"]";
            if (type.getKind()==TypeKind.TYPEVAR) {
                TypeParameterElement parameter=(TypeParameterElement)((TypeVariable)type).asElement();
                return "TYPEVAR["+owner(parameter.getGenericElement())+":"+parameter.getSimpleName()+"]";
            }
            if (type.getKind()==TypeKind.ARRAY) return "ARRAY["+describe(((ArrayType)type).getComponentType())+"]";
            if (type.getKind()==TypeKind.WILDCARD) {
                WildcardType wildcard=(WildcardType)type;
                return "WILDCARD[extends="+describe(wildcard.getExtendsBound())+",super="+describe(wildcard.getSuperBound())+"]";
            }
            if (type instanceof DeclaredType) {
                DeclaredType declared=(DeclaredType)type;
                TypeElement target=(TypeElement)declared.asElement();
                ModuleElement module=elements.getModuleOf(target);
                String origin=trees.getPath(target)!=null ? "SOURCE" : "CLASS";
                StringJoiner arguments=new StringJoiner(",");
                for(TypeMirror argument:declared.getTypeArguments()) arguments.add(describe(argument));
                return type.getKind()+"["+owner(target)+";module="+module.getQualifiedName()+";origin="+origin+";args=["+arguments+"]]";
            }
            return type.getKind()+"["+type+"]";
        }
        // A separate complete TYPE graph leaves legacy observation strings
        // unchanged, including enclosing generic owners absent from describe.
        String describeTypeSelection(TypeMirror type) {
            if (type == null || type.getKind() == TypeKind.NONE) return "<none>";
            if (type.getKind() == TypeKind.ARRAY) return "ARRAY["+describeTypeSelection(((ArrayType)type).getComponentType())+"]";
            if (type.getKind() == TypeKind.WILDCARD) {
                WildcardType wildcard=(WildcardType)type;
                return "WILDCARD[extends="+describeTypeSelection(wildcard.getExtendsBound())+",super="+describeTypeSelection(wildcard.getSuperBound())+"]";
            }
            if (type.getKind() == TypeKind.TYPEVAR) return describe(type);
            if (type.getKind() == TypeKind.DECLARED && type instanceof DeclaredType) {
                DeclaredType declared=(DeclaredType)type; TypeElement target=(TypeElement)declared.asElement();
                StringJoiner arguments=new StringJoiner(",");
                for(TypeMirror argument:declared.getTypeArguments()) arguments.add(describeTypeSelection(argument));
                return "DECLARED["+owner(target)+";module="+elements.getModuleOf(target).getQualifiedName()
                    +";origin="+(trees.getPath(target)!=null?"SOURCE":"CLASS")
                    +";enclosing="+describeTypeSelection(declared.getEnclosingType())+";args=["+arguments+"]]";
            }
            return type.getKind()+"["+type+"]";
        }
        void emitTypeSelection(String role, Tree node, TypeMirror type, Element declaration) {
            if(node==null) return;
            long start=positions.getStartPosition(unit,node),end=positions.getEndPosition(unit,node);
            if(start<0 || end<start || end>source.length()) return;
            record("TYPE_BIND",unit.getSourceFile().toUri().toString(),role,Long.toString(start),Long.toString(end),
                source.substring((int)start,(int)end),describeTypeSelection(type),owner(declaration),declaration==null?"":declaration.getKind().toString());
        }
        void emitFormalSelection(VariableTree node, Element declaration) {
            TreePath parent=getCurrentPath().getParentPath();
            if(parent==null || !(parent.getLeaf() instanceof MethodTree)) return;
            MethodTree callable=(MethodTree)parent.getLeaf();
            if(!callable.getParameters().stream().anyMatch(parameter->parameter==node)) return;
            long a=positions.getStartPosition(unit,callable),b=positions.getEndPosition(unit,callable);
            long c=positions.getStartPosition(unit,node),d=positions.getEndPosition(unit,node);
            if(a<0 || b<a || c<a || d<c || d>b || d>source.length()) return;
            record("FORMAL_BIND",unit.getSourceFile().toUri().toString(),Long.toString(a),Long.toString(b),
                Long.toString(c),Long.toString(d),source.substring((int)c,(int)d),node.getName().toString(),
                describeTypeSelection(declaration==null?null:declaration.asType()),owner(declaration),declaration==null?"":declaration.getKind().toString());
        }
        void emit(String role, Tree node, TypeMirror type, Element declaration) {
            if(node==null) node=getCurrentPath().getLeaf();
            long start=positions.getStartPosition(unit,node), end=positions.getEndPosition(unit,node);
            if(start<0 || end<0) return; // javac-generated nodes are not original declarations
            String slice=start>=0 && end>=start && end<=source.length() ? source.substring((int)start,(int)end) : "";
            record("BIND",unit.getSourceFile().toUri().toString(),role,Long.toString(start),Long.toString(end),slice,describe(type),owner(declaration),declaration==null?"":declaration.getKind().toString());
        }
        boolean emitInferredInitializerLocal(VariableTree node,Element actual) {
            InitializerScope scope=initializerScope(getCurrentPath());if(scope==null)return false;
            Tree written=node.getType();
            if(written!=null&&positions.getStartPosition(unit,written)>=scope.start
                    &&positions.getEndPosition(unit,written)>positions.getStartPosition(unit,written))return false;
            long a=positions.getStartPosition(unit,node),b=positions.getEndPosition(unit,node);
            if(!(actual instanceof VariableElement)||a<scope.start||b<=a||b>scope.end)
                throw new IllegalStateException("inferred initializer declaration lacks exact original anchor");
            // javac replaces var with a synthesized TypeTree after attribution.
            // Record the ACTUAL declaration and inferred mirror, never fabricate
            // a written TYPE range or scan the synthesized type's descendants.
            record("INIT_TYPE",unit.getSourceFile().toUri().toString(),Long.toString(scope.start),Long.toString(scope.end),
                "LOCAL_INFERRED",Long.toString(a),Long.toString(b),Long.toString(a),Long.toString(b),
                source.substring((int)a,(int)b),describeTypeSelection(actual.asType()),owner(actual),
                actual.getKind().toString(),"INFERRED_DECLARATION");
            return true;
        }
        @Override public Void visitVariable(VariableTree node, Void value) {
            Element declaration=trees.getElement(getCurrentPath());
            emit("VARIABLE:"+node.getName(),node.getType(),declaration==null?null:declaration.asType(),declaration);
            emitTypeSelection("VARIABLE:"+node.getName(),node.getType(),declaration==null?null:declaration.asType(),declaration);
            emitFormalSelection(node,declaration);
            if(emitInferredInitializerLocal(node,declaration)) {
                scan(node.getModifiers(),value);scan(node.getInitializer(),value);return null;
            }
            emitInitializerType("LOCAL",node.getType());
            return super.visitVariable(node,value);
        }
        @Override public Void visitMethod(MethodTree node, Void value) {
            Element declaration=trees.getElement(getCurrentPath());
            if(node.getReturnType()!=null) {
                TypeMirror selected=declaration instanceof ExecutableElement ? ((ExecutableElement)declaration).getReturnType():null;
                emit("RETURN:"+node.getName(),node.getReturnType(),selected,declaration);
                emitTypeSelection("RETURN:"+node.getName(),node.getReturnType(),selected,declaration);
            }
            return super.visitMethod(node,value);
        }
        // A separate owner-only channel: no argument or native carrier authority.
        void emitHierarchyOwner(ClassTree declaration, Tree written, String relation, int ordinal) {
            if(written==null)return;
            long a=positions.getStartPosition(unit,declaration),b=positions.getEndPosition(unit,declaration);
            long c=positions.getStartPosition(unit,written),d=positions.getEndPosition(unit,written);
            if(a<0||b<0||c<0||d<c||d>source.length())return;
            Element declaring=trees.getElement(getCurrentPath());
            TypeMirror mirror=trees.getTypeMirror(new TreePath(getCurrentPath(),written));
            if(!(declaring instanceof TypeElement)||!(mirror instanceof DeclaredType)||mirror.getKind()!=TypeKind.DECLARED)return;
            DeclaredType selected=(DeclaredType)mirror;
            // The current AST contract does not encode enclosing generic arguments.
            for(TypeMirror enclosing=selected.getEnclosingType();enclosing instanceof DeclaredType;
                enclosing=((DeclaredType)enclosing).getEnclosingType()) {
                if(!((DeclaredType)enclosing).getTypeArguments().isEmpty())return;
            }
            if(!(selected.asElement() instanceof TypeElement))return;
            TypeElement owner=(TypeElement)selected.asElement(),parent=(TypeElement)declaring;
            String canonical=owner.getQualifiedName().toString(),binary=elements.getBinaryName(owner).toString();
            if(canonical.isEmpty()||binary.isEmpty())return;
            TreePath declarationPath=trees.getPath(owner);
            String origin="CLASS",uri="",start="",end="";
            if(declarationPath!=null) {
                CompilationUnitTree target=declarationPath.getCompilationUnit();
                long x=positions.getStartPosition(target,declarationPath.getLeaf()),y=positions.getEndPosition(target,declarationPath.getLeaf());
                if(x<0||y<0)return;
                origin="SOURCE";uri=target.getSourceFile().toUri().toString();start=Long.toString(x);end=Long.toString(y);
            }
            record("HIERARCHY_OWNER",unit.getSourceFile().toUri().toString(),Long.toString(a),Long.toString(b),relation,Integer.toString(ordinal),
                Long.toString(c),Long.toString(d),source.substring((int)c,(int)d),canonical,binary,origin,
                elements.getModuleOf(owner).getQualifiedName().toString(),uri,start,end,owner.getKind().toString(),
                parent.getQualifiedName().toString(),elements.getBinaryName(parent).toString());
        }
        @Override public Void visitClass(ClassTree node, Void value) {
            Element declaration=trees.getElement(getCurrentPath());
            if(declaration instanceof TypeElement) {
                TypeElement target=(TypeElement)declaration;
                if(node.getExtendsClause()!=null) emit("EXTENDS:"+node.getSimpleName(),node.getExtendsClause(),target.getSuperclass(),target);
                if(node.getExtendsClause()!=null)emitHierarchyOwner(node,node.getExtendsClause(),"EXTENDS",0);
                String relation=target.getKind()==ElementKind.INTERFACE?"EXTENDS":"IMPLEMENTS";
                int ordinal=0;for(Tree written:node.getImplementsClause())emitHierarchyOwner(node,written,relation,ordinal++);
                emitObjectEqualsDispatch(node,target);
                emitObjectHashDispatch(node,target);
            }
            return super.visitClass(node,value);
        }
        void emitObjectEqualsDispatch(ClassTree node, TypeElement target) {
            long start=positions.getStartPosition(unit,node),end=positions.getEndPosition(unit,node);
            if(start<0||end<0)return;
            TypeElement object=elements.getTypeElement("java.lang.Object");
            if(object==null||!elements.getModuleOf(object).getQualifiedName().contentEquals("java.base"))return;
            ExecutableElement root=null;
            for(Element element:object.getEnclosedElements())if(element instanceof ExecutableElement) {
                ExecutableElement method=(ExecutableElement)element;
                if(method.getSimpleName().contentEquals("equals")&&method.getParameters().size()==1
                    &&types.isSameType(method.getParameters().get(0).asType(),object.asType()))root=method;
            }
            if(root==null)return;
            // Interfaces may redeclare Object.equals abstractly. In that
            // case getAllMembers omits the actual Object class method; select
            // the nearest class implementation from the real superclass chain.
            List<ExecutableElement> selected=new ArrayList<>();
            TypeElement current=target;
            Set<String> visitedClasses=new HashSet<>();
            while(current!=null&&current.getKind()!=ElementKind.INTERFACE
                &&visitedClasses.add(elements.getBinaryName(current).toString())) {
                for(Element element:current.getEnclosedElements())if(element instanceof ExecutableElement) {
                    ExecutableElement method=(ExecutableElement)element;
                    if(method.equals(root)||elements.overrides(method,root,target))selected.add(method);
                }
                if(!selected.isEmpty())break; // abstract/native overrides also hide Object
                Element parent=types.asElement(current.getSuperclass());
                current=parent instanceof TypeElement?(TypeElement)parent:null;
            }
            String outcome="UNKNOWN",methodOwner="",methodUri="",methodStart="",methodEnd="",descriptor="";
            if(selected.size()==1) {
                ExecutableElement method=selected.get(0);methodOwner=owner(method.getEnclosingElement());descriptor=types.erasure(method.asType()).toString();
                TreePath path=trees.getPath(method);
                if(method.equals(root))outcome="OBJECT";
                else if(path!=null&&!method.getModifiers().contains(Modifier.ABSTRACT)
                    &&!method.getModifiers().contains(Modifier.NATIVE)
                    &&path.getLeaf() instanceof MethodTree&&((MethodTree)path.getLeaf()).getBody()!=null) {
                    CompilationUnitTree declarationUnit=path.getCompilationUnit();
                    long a=positions.getStartPosition(declarationUnit,path.getLeaf()),b=positions.getEndPosition(declarationUnit,path.getLeaf());
                    if(a>=0&&b>=0) {outcome="SOURCE";methodUri=declarationUnit.getSourceFile().toUri().toString();methodStart=Long.toString(a);methodEnd=Long.toString(b);}
                } else outcome="OTHER";
            }
            record("OBJECT_EQUALS",unit.getSourceFile().toUri().toString(),Long.toString(start),Long.toString(end),
                target.getQualifiedName().toString(),elements.getBinaryName(target).toString(),outcome,methodOwner,methodUri,methodStart,methodEnd,descriptor);
        }
        void emitObjectHashDispatch(ClassTree node, TypeElement target) {
            long start=positions.getStartPosition(unit,node),end=positions.getEndPosition(unit,node);
            if(start<0||end<0)return;
            TypeElement object=elements.getTypeElement("java.lang.Object");
            if(object==null||!elements.getModuleOf(object).getQualifiedName().contentEquals("java.base"))return;
            ExecutableElement root=null;
            for(Element element:object.getEnclosedElements())if(element instanceof ExecutableElement) {
                ExecutableElement method=(ExecutableElement)element;
                if(method.getSimpleName().contentEquals("hashCode")&&method.getParameters().isEmpty()
                    &&method.getReturnType().getKind()==TypeKind.INT)root=method;
            }
            if(root==null)return;
            List<ExecutableElement> selected=new ArrayList<>();
            for(Element element:elements.getAllMembers(target))if(element instanceof ExecutableElement) {
                ExecutableElement method=(ExecutableElement)element;
                Element enclosing=method.getEnclosingElement();
                if(!(enclosing instanceof TypeElement)||enclosing.getKind()==ElementKind.INTERFACE)continue;
                if(method.equals(root)||elements.overrides(method,root,target))selected.add(method);
            }
            String outcome="UNKNOWN",methodOwner="",methodUri="",methodStart="",methodEnd="",descriptor="";
            if(selected.size()==1) {
                ExecutableElement method=selected.get(0);methodOwner=owner(method.getEnclosingElement());descriptor=types.erasure(method.asType()).toString();
                TreePath path=trees.getPath(method);
                if(method.equals(root))outcome="OBJECT";
                else if(path!=null&&!method.getModifiers().contains(Modifier.ABSTRACT)) {
                    CompilationUnitTree declarationUnit=path.getCompilationUnit();
                    long a=positions.getStartPosition(declarationUnit,path.getLeaf()),b=positions.getEndPosition(declarationUnit,path.getLeaf());
                    if(a>=0&&b>=0) {outcome="SOURCE";methodUri=declarationUnit.getSourceFile().toUri().toString();methodStart=Long.toString(a);methodEnd=Long.toString(b);}
                } else outcome="OTHER";
            }
            record("OBJECT_HASH",unit.getSourceFile().toUri().toString(),Long.toString(start),Long.toString(end),
                target.getQualifiedName().toString(),elements.getBinaryName(target).toString(),outcome,methodOwner,methodUri,methodStart,methodEnd,descriptor);
        }
        @Override public Void visitNewClass(NewClassTree node, Void value) {
            emitExecutableEdge(node,true);
            emitConstructorEdge(node,"NEW");
            emitInitializerType("NEW_WRITTEN",node.getIdentifier());
            for(Tree argument:node.getTypeArguments())emitInitializerType("NEW_TYPE_ARGUMENT",argument);
            emit("NEW_INFERRED",node,trees.getTypeMirror(getCurrentPath()),trees.getElement(getCurrentPath()));
            if(node.getClassBody()!=null) {
                long a=positions.getStartPosition(unit,node),b=positions.getEndPosition(unit,node);
                long c=positions.getStartPosition(unit,node.getClassBody()),d=positions.getEndPosition(unit,node.getClassBody());
                TypeMirror actual=trees.getTypeMirror(getCurrentPath());
                if(a>=0&&b>=0&&c>=0&&d>=0&&actual instanceof DeclaredType
                    &&((DeclaredType)actual).asElement() instanceof TypeElement) {
                    TypeElement target=(TypeElement)((DeclaredType)actual).asElement();
                    record("ANONYMOUS_CLASS",unit.getSourceFile().toUri().toString(),Long.toString(a),Long.toString(b),
                        Long.toString(c),Long.toString(d),elements.getBinaryName(target).toString(),
                        describe(trees.getTypeMirror(new TreePath(getCurrentPath(),node.getIdentifier()))),
                        describe(actual),owner(trees.getElement(getCurrentPath())));
                }
            }
            return super.visitNewClass(node,value);
        }
    }
    // Original enhanced-for identity and actual javac lowering are separate
    // from source MethodInvocationTree authority.
    static final class Iterations implements TaskListener {
        final JavacTask task;final Trees trees;final ResultUses uses;final List<Loop> loops=new ArrayList<>();
        final Set<TypeElement> generated=Collections.newSetFromMap(new IdentityHashMap<>());
        Iterations(JavacTask task,Trees trees,ResultUses uses){this.task=task;this.trees=trees;this.uses=uses;}
        static final class Loop {
            Scan scan;CompilationUnitTree unit;TypeElement owner;EnhancedForLoopTree original;ExpressionTree iterable;VariableElement variable,iterator;
            TypeMirror iterableType;String[] row;ForLoopTree generated;List<Tree> generatedParents;MemberSelectTree select;
            MethodInvocationTree rootCall;int observations;boolean bound;String reason="MISSING_GENERATE_OBSERVATION";
            List<String> pre=new ArrayList<>(),elements=new ArrayList<>();String iteratorMember="",hasMember="",nextMember="";
        }
        String[] triple(Scan s,Tree tree){long a=s.positions.getStartPosition(s.unit,tree),b=s.positions.getEndPosition(s.unit,tree);if(a<0||b<a||b>s.source.length())return new String[]{"","",""};return new String[]{Long.toString(a),Long.toString(b),s.source.substring((int)a,(int)b)};}
        void put(String[] row,int offset,String[] values){System.arraycopy(values,0,row,offset,values.length);}
        List<DeclaredType> views(TypeMirror root,TypeElement target){List<TypeMirror> todo=new ArrayList<>(),seen=new ArrayList<>();List<DeclaredType> found=new ArrayList<>();todo.add(root);while(!todo.isEmpty()){TypeMirror t=todo.remove(0);if(seen.stream().anyMatch(s->task.getTypes().isSameType(s,t)))continue;if(seen.size()>256)throw new IllegalArgumentException("SUPERTYPE_BOUND");seen.add(t);if(t instanceof DeclaredType&&((DeclaredType)t).asElement().equals(target))found.add((DeclaredType)t);todo.addAll(task.getTypes().directSupertypes(t));}return found;}
        void capture(CompilationUnitTree unit)throws IOException {
            new Scan(trees,task.getElements(),task.getTypes(),unit){
                @Override public Void visitEnhancedForLoop(EnhancedForLoopTree node,Void ignored){
                    ExecutableContext c=executableContext(node);if(c==null)return super.visitEnhancedForLoop(node,ignored);
                    Loop l=new Loop();l.scan=this;l.unit=unit;l.owner=c.owner;l.original=node;l.iterable=node.getExpression();
                    Element variable=trees.getElement(new TreePath(getCurrentPath(),node.getVariable()));if(!(variable instanceof VariableElement))return super.visitEnhancedForLoop(node,ignored);l.variable=(VariableElement)variable;
                    l.iterableType=trees.getTypeMirror(new TreePath(getCurrentPath(),l.iterable));String[] r=new String[46];Arrays.fill(r,"");l.row=r;
                    r[0]=unit.getSourceFile().toUri().toString();r[1]=c.kind;put(r,2,new String[]{Long.toString(c.start),Long.toString(c.end),source.substring((int)c.start,(int)c.end)});r[5]=c.name;
                    put(r,6,new String[]{Long.toString(c.ownerStart),Long.toString(c.ownerEnd),source.substring((int)c.ownerStart,(int)c.ownerEnd)});r[9]=elements.getBinaryName(c.owner).toString();
                    put(r,10,triple(this,node));put(r,13,triple(this,l.iterable));put(r,16,triple(this,node.getVariable()));put(r,19,triple(this,node.getVariable().getType()));put(r,22,triple(this,node.getStatement()));r[25]=l.variable.getSimpleName().toString();
                    r[26]=l.iterableType.getKind().name();r[27]=describeTypeSelection(l.iterableType);r[28]=jvmTypeDescriptor(l.iterableType);r[29]=l.variable.asType().getKind().name();r[30]=describeTypeSelection(l.variable.asType());r[31]=jvmTypeDescriptor(l.variable.asType());r[43]="PUBLIC_JAVAC_DERIVED_ITERATION_V1";
                    ExpressionTree e=l.iterable;while(e instanceof ParenthesizedTree)e=((ParenthesizedTree)e).getExpression();if(e instanceof MethodInvocationTree){l.rootCall=(MethodInvocationTree)e;put(r,38,triple(this,e));}
                    try{if(unrepresentedOperatorOwner(c.owner))throw new IllegalArgumentException("UNREPRESENTED_CALLER");if(r[19].isEmpty())throw new IllegalArgumentException("INFERRED_VARIABLE_TYPE_FRONTIER");
                        if(l.iterableType.getKind()==TypeKind.ARRAY){r[41]="ARRAY_ROUTE";l.reason="";}
                        else{List<DeclaredType> iterable=views(l.iterableType,elements.getTypeElement("java.lang.Iterable"));if(iterable.size()!=1)throw new IllegalArgumentException("ITERABLE_VIEW_NOT_UNIQUE");r[32]=describeTypeSelection(iterable.get(0));if(l.variable.asType().getKind().isPrimitive())throw new IllegalArgumentException("ELEMENT_UNBOXING_FRONTIER");}
                    }catch(IllegalArgumentException unsupported){l.reason=unsupported.getMessage();r[41]="UNSUPPORTED";}
                    loops.add(l);return super.visitEnhancedForLoop(node,ignored);
                }
            }.scan(unit,null);
        }
        List<Tree> plus(List<Tree> parents,Tree node){List<Tree> out=new ArrayList<>(parents);out.add(node);return out;}
        TreePath path(Loop l,List<Tree> parents,Tree node){TreePath p=new TreePath(l.unit);for(Tree parent:parents)if(parent!=l.unit)p=new TreePath(p,parent);return new TreePath(p,node);}
        String member(Loop l,MethodInvocationTree call,List<Tree> parents,TypeMirror receiver,String role,String name,String descriptor){
            Element selected=trees.getElement(path(l,parents,call));if(!(selected instanceof ExecutableElement))throw new IllegalArgumentException("MISSING_DERIVED_MEMBER");ExecutableElement m=(ExecutableElement)selected;TypeElement owner=(TypeElement)m.getEnclosingElement();
            if(!m.getSimpleName().contentEquals(name)||!l.scan.descriptorOf((ExecutableType)task.getTypes().erasure(m.asType())).equals(descriptor)||trees.getPath(owner)!=null||!task.getElements().getModuleOf(owner).getQualifiedName().contentEquals("java.base")||owner.getNestingKind()!=NestingKind.TOP_LEVEL||!owner.getModifiers().contains(Modifier.PUBLIC)||!m.getModifiers().contains(Modifier.PUBLIC)||m.getModifiers().contains(Modifier.STATIC))throw new IllegalArgumentException("DERIVED_MEMBER_PROFILE");
            List<DeclaredType> view=views(receiver,owner);if(view.size()!=1)throw new IllegalArgumentException("DERIVED_MEMBER_VIEW");ExecutableType inst=(ExecutableType)task.getTypes().asMemberOf(view.get(0),m);
            String[] f={role,task.getElements().getBinaryName(owner).toString(),"java.base","CLASS",name,descriptor,l.scan.descriptorOf(inst),"true","true",Boolean.toString(owner.getKind().isInterface()),"true","false","PUBLIC_JAVAC_DERIVED_MEMBER_V1"};StringJoiner out=new StringJoiner("\t");out.add("DERIVED_ITERATION_MEMBER_V1");for(String value:f)out.add(Base64.getEncoder().encodeToString(value.getBytes(StandardCharsets.UTF_8)));return out.toString();
        }
        void join(Loop l,Tree node,List<Tree> parents){
            l.observations++;Tree current=node;int at=parents.size()-1;l.pre.clear();
            while(at>=0){Tree p=parents.get(at);if(p instanceof ParenthesizedTree&&((ParenthesizedTree)p).getExpression()==current){current=p;at--;continue;}if(p instanceof TypeCastTree&&!uses.originals.containsKey(p)&&((TypeCastTree)p).getExpression()==current){TypeCastTree cast=(TypeCastTree)p;l.pre.add(uses.target(trees.getTypeMirror(new TreePath(path(l,parents.subList(0,at),cast),cast.getType())),l.scan));current=p;at--;continue;}break;}
            if(l.observations!=1||at<3||!(parents.get(at) instanceof MemberSelectTree)||!(parents.get(at-1) instanceof MethodInvocationTree)||!(parents.get(at-2) instanceof VariableTree)||!(parents.get(at-3) instanceof ForLoopTree))throw new IllegalArgumentException("ITERABLE_IDENTITY_JOIN");
            MemberSelectTree select=(MemberSelectTree)parents.get(at);MethodInvocationTree call=(MethodInvocationTree)parents.get(at-1);VariableTree variable=(VariableTree)parents.get(at-2);ForLoopTree generated=(ForLoopTree)parents.get(at-3);
            if(select.getExpression()!=current||call.getMethodSelect()!=select||!call.getArguments().isEmpty()||variable.getInitializer()!=call||!generated.getInitializer().contains(variable)||uses.originals.containsKey(select)||uses.originals.containsKey(call)||uses.originals.containsKey(generated))throw new IllegalArgumentException("ITERABLE_LOWERING_STRUCTURE");
            if(!l.pre.isEmpty()&&l.rootCall==null)throw new IllegalArgumentException("NONCALL_ITERABLE_COMPLETION");
            l.iteratorMember=member(l,call,parents.subList(0,at-1),l.iterableType,"ITERATOR","iterator","()Ljava/util/Iterator;");
            Element it=trees.getElement(path(l,parents.subList(0,at-2),variable));if(!(it instanceof VariableElement))throw new IllegalArgumentException("ITERATOR_VARIABLE_MISSING");l.iterator=(VariableElement)it;l.generated=generated;l.generatedParents=new ArrayList<>(parents.subList(0,at-3));l.select=select;
        }
        void inspect(Loop l){final int[] has={0},next={0};new TreeScanner<Void,List<Tree>>(){
            @Override public Void scan(Tree node,List<Tree> parents){if(node==null)return null;if(!uses.publicGenerateExpression(node))throw new IllegalArgumentException("NON_PUBLIC_GENERATE_SUBTREE");
                if(node instanceof MethodInvocationTree&&((MethodInvocationTree)node).getMethodSelect() instanceof MemberSelectTree){MethodInvocationTree call=(MethodInvocationTree)node;MemberSelectTree select=(MemberSelectTree)call.getMethodSelect();Element receiver=trees.getElement(new TreePath(path(l,plus(parents,node),select),select.getExpression()));
                    if(receiver==l.iterator){if(!call.getArguments().isEmpty())throw new IllegalArgumentException("PROTOCOL_ARGUMENTS");if(call==l.generated.getCondition()){has[0]++;l.hasMember=member(l,call,parents,l.iterator.asType(),"HAS_NEXT","hasNext","()Z");}
                        else{List<String> tape=new ArrayList<>();Tree child=node;int i=parents.size()-1;for(;i>=0;i--){Tree p=parents.get(i);if(p instanceof ParenthesizedTree&&((ParenthesizedTree)p).getExpression()==child){child=p;continue;}if(p instanceof TypeCastTree&&((TypeCastTree)p).getExpression()==child&&!uses.originals.containsKey(p)){TypeCastTree cast=(TypeCastTree)p;tape.add(uses.target(trees.getTypeMirror(new TreePath(path(l,parents.subList(0,i),cast),cast.getType())),l.scan));child=p;continue;}break;}
                            if(i<0||!(parents.get(i) instanceof VariableTree)||((VariableTree)parents.get(i)).getInitializer()!=child||trees.getElement(path(l,parents.subList(0,i),parents.get(i)))!=l.variable)throw new IllegalArgumentException("ELEMENT_VARIABLE_IDENTITY");next[0]++;l.bound=true;l.elements=tape;l.nextMember=member(l,call,parents,l.iterator.asType(),"NEXT","next","()Ljava/lang/Object;");}
                    }}return super.scan(node,plus(parents,node));}
        }.scan(l.generated,l.generatedParents);if(has[0]!=1||next[0]!=1)throw new IllegalArgumentException("PROTOCOL_IDENTITY_COUNT");}
        @Override public void started(TaskEvent event){if(event.getKind()!=TaskEvent.Kind.GENERATE)return;TypeElement owner=event.getTypeElement();ClassTree root=uses.roots.get(owner);if(root==null)return;boolean repeated=!generated.add(owner);final boolean[] opaque={false};
            new TreeScanner<Void,List<Tree>>(){@Override public Void visitClass(ClassTree node,List<Tree> parents){return node==root?super.visitClass(node,parents):null;}
                @Override public Void scan(Tree node,List<Tree> parents){if(node==null)return null;if(!uses.publicGenerateExpression(node)){opaque[0]=true;return null;}for(Loop l:loops)if(l.owner==owner&&node==l.iterable&&!l.row[41].equals("ARRAY_ROUTE")&&!l.row[41].equals("UNSUPPORTED")){try{join(l,node,parents);inspect(l);l.reason="";}catch(IllegalArgumentException unsupported){l.reason=unsupported.getMessage();}}return super.scan(node,plus(parents,node));}
            }.scan(root,List.of());for(Loop l:loops)if(l.owner==owner&&!l.row[41].equals("ARRAY_ROUTE")){if(repeated||opaque[0])l.reason=repeated?"REPEATED_CLASS_GENERATE":"NON_PUBLIC_GENERATE_SUBTREE";if(l.reason.isEmpty()&&l.observations==1&&l.bound)l.row[41]="POSITIVE";else l.row[41]="UNSUPPORTED";}}
        @Override public void finished(TaskEvent event){}
        Loop consumer(Tree call,Tree parent){for(Loop l:loops)if(l.rootCall==call&&l.select==parent&&l.row[41].equals("POSITIVE"))return l;return null;}
        void completeConsumers(){for(Loop l:loops){ResultUses.Call call=l.rootCall==null?null:uses.calls.get(l.rootCall);
            if(call!=null&&call.iterationConsumer==l&&(!l.row[41].equals("POSITIVE")||!call.status.startsWith("POSITIVE")||!call.tape.equals(String.join("\n",l.pre)))){
                l.row[41]="UNSUPPORTED";l.reason="ITERABLE_COMPLETION_IDENTITY_FRONTIER";call.status="UNSUPPORTED";call.reason=l.reason;call.tape="";call.iterationConsumer=null;
            }}}
        void emit(){for(Loop l:loops){String[] r=l.row;r[33]=l.row[41].equals("POSITIVE")?l.iteratorMember:"";r[34]=l.row[41].equals("POSITIVE")?l.hasMember:"";r[35]=l.row[41].equals("POSITIVE")?l.nextMember:"";r[36]=l.row[41].equals("POSITIVE")?String.join("\n",l.elements):"";r[37]=l.row[41].equals("POSITIVE")?String.join("\n",l.pre):"";r[42]=l.reason;r[44]=Integer.toString(l.observations);r[45]=Boolean.toString(l.bound);record("EXECUTABLE_ITERATION_V1",r);
                ResultUses.Call call=l.rootCall==null?null:uses.calls.get(l.rootCall);if(call!=null&&call.iterationConsumer==l&&call.status.startsWith("POSITIVE")&&r[41].equals("POSITIVE")){List<String> sidecar=new ArrayList<>(Arrays.asList(Arrays.copyOf(r,10)));sidecar.addAll(Arrays.asList(Arrays.copyOfRange(r,10,13)));sidecar.addAll(Arrays.asList(Arrays.copyOfRange(r,38,41)));sidecar.add("EXACT_ORIGINAL_ITERABLE_CALL_RECEIVER_V1");record("RESULT_USE_ITERATION_CONSUMER_V1",sidecar.toArray(new String[0]));}}
            record("ITERATION_EPOCH_V1",Integer.toString(loops.size()),"0","PUBLIC_JAVAC_DERIVED_ITERATION_V1");}
    }

    // JVM-only public-javac functional observations. Original bytes below are
    // metadata evidence only, never executable Source scaffold assets.
    static final class Functionals implements TaskListener {
        final JavacTask task;final Trees trees;final ResultUses uses;final List<Site> sites=new ArrayList<>();
        final Set<TypeElement> generated=Collections.newSetFromMap(new IdentityHashMap<>());
        static final class Site {
            Scan scan;CompilationUnitTree unit;Tree tree,body;TypeElement owner;String[] row,reference;
            List<VariableElement> parameters=new ArrayList<>();ExecutableType ground;int observations;String fieldIdentity="";
        }
        Functionals(JavacTask task,Trees trees,ResultUses uses){this.task=task;this.trees=trees;this.uses=uses;}
        static String tuple(String...fields){StringJoiner out=new StringJoiner("\t");for(String f:fields)out.add(Base64.getEncoder().encodeToString(f.getBytes(StandardCharsets.UTF_8)));return out.toString();}
        String origin(TypeElement type){return uses.sourceTargetFacts.containsKey(type)?"SOURCE":"CLASS";}
        // Materialize selected-member facts before GENERATE mutates the trees.
        // A selection is metadata, not an executable factory/body receipt.
        void reference(Site site,MemberReferenceTree node,TreePath current) {
            Scan scan=site.scan;String[] r=new String[30];Arrays.fill(r,"");site.reference=r;
            r[0]=site.row[0];r[1]=site.row[11];r[2]=site.row[12];r[3]=site.row[13];
            Tree qualifier=node.getQualifierExpression();
            long a=scan.positions.getStartPosition(site.unit,qualifier),b=scan.positions.getEndPosition(site.unit,qualifier);
            if(a<0||b<=a||b>scan.source.length())throw new IllegalStateException("method reference qualifier position missing");
            r[4]=Long.toString(a);r[5]=Long.toString(b);r[6]=scan.source.substring((int)a,(int)b);
            r[7]=node.getMode().name();r[9]=qualifier.getKind().name();
            r[23]="PUBLIC_JAVAC_ORIGINAL_METHOD_REFERENCE_SELECTION_V2";r[24]="UNSUPPORTED";r[25]="NON_EXECUTABLE_REFERENCE_TARGET";
            boolean nested=false;
            for(TreePath at=current.getParentPath();at!=null;at=at.getParentPath()) {
                if(at.getLeaf() instanceof LambdaExpressionTree)nested=true;
                if(at.getLeaf() instanceof MethodTree) {
                    Element parent=trees.getElement(at);
                    if(parent instanceof ExecutableElement) {
                        ExecutableElement executable=(ExecutableElement)parent;
                        r[26]=executable.getSimpleName().toString();r[27]=scan.descriptorOf((ExecutableType)scan.types.erasure(executable.asType()));
                        r[28]=scan.modifiers(executable);r[29]=nested?"NESTED_FUNCTIONAL":"DIRECT_NAMED";
                    }
                    break;
                }
                if(at.getLeaf() instanceof ClassTree)break;
            }
            Element selected=trees.getElement(current);
            if(!(selected instanceof ExecutableElement))return;
            ExecutableElement method=(ExecutableElement)selected;
            if(!(method.getEnclosingElement() instanceof TypeElement)||site.owner==null)return;
            TreePath qp=new TreePath(current,qualifier);Element qe=trees.getElement(qp);TypeMirror qt=trees.getTypeMirror(qp);
            // javac models array constructors with a pseudo executable/owner
            // outside the declared-type/module world. Keep a diagnostic, not
            // an ordinary member receipt or a global analysis failure.
            if(node.getMode()==MemberReferenceTree.ReferenceMode.NEW&&qt.getKind()==TypeKind.ARRAY){r[25]="ARRAY_CONSTRUCTOR_REFERENCE";return;}
            r[8]=qe==null?"NONE":qe.getKind().name();r[10]=scan.describeTypeSelection(qt);r[11]=scan.jvmTypeDescriptor(qt);
            r[12]=uses.target(method.getEnclosingElement().asType(),scan);
            r[13]=method.getKind().name();r[14]=method.getSimpleName().toString();
            r[15]=scan.descriptorOf((ExecutableType)scan.types.erasure(method.asType()));
            r[16]=scan.modifiers(method);r[17]=Boolean.toString(method.isVarArgs());
            TreePath declaration=trees.getPath(method);
            if(declaration!=null&&uses.sourceTargetFacts.containsKey((TypeElement)method.getEnclosingElement())) {
                CompilationUnitTree unit=declaration.getCompilationUnit();Tree tree=declaration.getLeaf();
                long start=scan.positions.getStartPosition(unit,tree),end=scan.positions.getEndPosition(unit,tree);
                if(start>=0&&end>start)try {
                    String text=unit.getSourceFile().getCharContent(true).toString();
                    r[18]=unit.getSourceFile().toUri().toString();r[19]=Long.toString(start);r[20]=Long.toString(end);r[21]=text.substring((int)start,(int)end);
                }catch(IOException failure){throw new IllegalStateException(failure);}
            }
            r[22]=uses.target(site.owner.asType(),scan);r[24]="SELECTED";r[25]="";
        }
        void unsupported(Site site,String reason){site.row[42]="UNSUPPORTED";site.row[43]=reason;site.row[46]="";}
        boolean objectMethod(ExecutableElement method,Scan scan){
            TypeElement object=scan.elements.getTypeElement("java.lang.Object");
            for(Element e:object.getEnclosedElements())if(e instanceof ExecutableElement&&e.getModifiers().contains(Modifier.PUBLIC)&&!e.getModifiers().contains(Modifier.STATIC)
                &&e.getSimpleName().contentEquals(method.getSimpleName())&&scan.types.isSubsignature((ExecutableType)method.asType(),(ExecutableType)e.asType()))return true;
            return false;
        }
        boolean methodVariables(TypeMirror type,Element method){
            if(type.getKind()==TypeKind.TYPEVAR)return ((TypeVariable)type).asElement() instanceof TypeParameterElement
                && ((TypeParameterElement)((TypeVariable)type).asElement()).getGenericElement()==method;
            if(type.getKind()==TypeKind.ARRAY)return methodVariables(((ArrayType)type).getComponentType(),method);
            if(type instanceof DeclaredType){DeclaredType declared=(DeclaredType)type;
                if(declared.getEnclosingType().getKind()!=TypeKind.NONE&&!methodVariables(declared.getEnclosingType(),method))return false;
                for(TypeMirror argument:declared.getTypeArguments())if(!methodVariables(argument,method))return false;return true;}
            if(type.getKind()==TypeKind.WILDCARD)return false;
            return true;
        }
        void capture(CompilationUnitTree unit)throws IOException {
            new Scan(trees,task.getElements(),task.getTypes(),unit) {
                void functional(Tree node,boolean lambda) {
                    Site site=new Site();site.scan=this;site.unit=unit;site.tree=node;site.body=lambda?((LambdaExpressionTree)node).getBody():node;
                    String[] r=new String[51];Arrays.fill(r,"");site.row=r;r[0]=unit.getSourceFile().toUri().toString();r[10]=lambda?"LAMBDA":"METHOD_REFERENCE";
                    long a=positions.getStartPosition(unit,node),b=positions.getEndPosition(unit,node),ba=positions.getStartPosition(unit,site.body),bb=positions.getEndPosition(unit,site.body);
                    if(a<0||b<=a||b>source.length()||ba<a||bb<=ba||bb>b)throw new IllegalStateException("functional source span unavailable");
                    r[11]=Long.toString(a);r[12]=Long.toString(b);r[13]=source.substring((int)a,(int)b);r[14]=Long.toString(ba);r[15]=Long.toString(bb);r[16]=source.substring((int)ba,(int)bb);
                    r[17]=lambda?(((LambdaExpressionTree)node).getBody() instanceof BlockTree?"BLOCK":"EXPRESSION"):"REFERENCE";r[33]="false";r[41]="0";r[42]="UNSUPPORTED";r[43]=lambda?"MISSING_ORIGINAL_BODY_GENERATE_JOIN":"METHOD_REFERENCE_FRONTIER";r[45]="PUBLIC_JAVAC_FUNCTIONAL_BODY_IDENTITY_AND_RETURN_V2";r[49]="false";
                    ExecutableContext c=executableContext(node);
                    if(c!=null){r[1]=c.kind;r[2]=Long.toString(c.start);r[3]=Long.toString(c.end);r[4]=source.substring((int)c.start,(int)c.end);r[5]=c.name;r[6]=Long.toString(c.ownerStart);r[7]=Long.toString(c.ownerEnd);r[8]=source.substring((int)c.ownerStart,(int)c.ownerEnd);r[9]=elements.getBinaryName(c.owner).toString();}
                    for(TreePath p=getCurrentPath();p!=null;p=p.getParentPath())if(p.getLeaf() instanceof ClassTree){Element e=trees.getElement(p);if(e instanceof TypeElement)site.owner=(TypeElement)e;break;}
                    sites.add(site);
                    if(!lambda)reference(site,(MemberReferenceTree)node,getCurrentPath());
                    TypeMirror target=trees.getTypeMirror(getCurrentPath());
                    if(!(target instanceof DeclaredType)){unsupported(site,"NON_DECLARED_FUNCTIONAL_TARGET");return;}
                    DeclaredType actual=(DeclaredType)target;TypeElement targetOwner=(TypeElement)actual.asElement();
                    r[18]=describeTypeSelection(target);r[19]=jvmTypeDescriptor(target);r[20]=uses.target(target,this);r[47]=targetOwner.getKind().name();
                    if(!elements.isFunctionalInterface(targetOwner)){unsupported(site,"NON_FUNCTIONAL_TARGET");return;}
                    List<ExecutableElement> candidates=new ArrayList<>();
                    for(Element e:elements.getAllMembers(targetOwner))if(e instanceof ExecutableElement&&e.getKind()==ElementKind.METHOD&&e.getModifiers().contains(Modifier.ABSTRACT)&&!e.getModifiers().contains(Modifier.STATIC)&&!objectMethod((ExecutableElement)e,this))candidates.add((ExecutableElement)e);
                    if(candidates.size()!=1){unsupported(site,"NON_UNIQUE_PUBLIC_SAM");return;}
                    ExecutableElement sam=candidates.get(0);TypeElement samOwner=(TypeElement)sam.getEnclosingElement();TypeMirror member=types.asMemberOf(actual,sam);
                    if(!(member instanceof ExecutableType)){unsupported(site,"NON_EXECUTABLE_GROUND_SAM");return;}
                    site.ground=(ExecutableType)member;
                    r[21]=elements.getBinaryName(samOwner).toString();r[22]=elements.getModuleOf(samOwner).getQualifiedName().toString();r[23]=origin(samOwner);r[24]=sam.getSimpleName().toString();r[25]=descriptorOf((ExecutableType)types.erasure(sam.asType()));r[26]=descriptorOf(site.ground);
                    List<String> graphs=new ArrayList<>();for(TypeMirror p:site.ground.getParameterTypes())graphs.add(describeTypeSelection(p));r[27]=String.join("\n",graphs);r[28]=describeTypeSelection(site.ground.getReturnType());r[29]=uses.target(samOwner.asType(),this);r[30]=modifiers(sam);r[48]=samOwner.getKind().name();
                    if(!lambda)return;
                    LambdaExpressionTree expression=(LambdaExpressionTree)node;List<String> params=new ArrayList<>();int index=0;
                    for(VariableTree p:expression.getParameters()){
                        TreePath path=new TreePath(getCurrentPath(),p);Element e=trees.getElement(path);long pa=positions.getStartPosition(unit,p),pb=positions.getEndPosition(unit,p);
                        if(!(e instanceof VariableElement)||pa<a||pb<=pa||pb>b){unsupported(site,"UNREPRESENTED_LAMBDA_PARAMETER");return;}
                        VariableElement variable=(VariableElement)e;site.parameters.add(variable);
                        params.add(tuple(Integer.toString(index++),Long.toString(pa),Long.toString(pb),source.substring((int)pa,(int)pb),variable.getSimpleName().toString(),describeTypeSelection(variable.asType()),jvmTypeDescriptor(variable.asType()),variable.getKind().name(),modifiers(variable)));
                    }
                    r[31]=String.join("\n",params);
                    TreePath bodyPath=new TreePath(getCurrentPath(),site.body);TypeMirror bodyType=trees.getTypeMirror(bodyPath);if(bodyType!=null){r[34]=describeTypeSelection(bodyType);if(bodyType.getKind()!=TypeKind.NONE)r[35]=jvmTypeDescriptor(bodyType);}
                    // A distinct original-source proof, never a claimed GEN body
                    // observation. Rust must independently join the exact final
                    // field store to an LMF factory and authenticate identity Code.
                    TreePath parent=getCurrentPath().getParentPath();
                    if(site.body instanceof IdentifierTree && parent!=null && parent.getLeaf() instanceof VariableTree
                        && ((VariableTree)parent.getLeaf()).getInitializer()==node) {
                        Element field=trees.getElement(parent),returned=trees.getElement(bodyPath);
                        if(field instanceof VariableElement && field.getKind()==ElementKind.FIELD
                            && field.getEnclosingElement()==site.owner && field.getModifiers().containsAll(Set.of(Modifier.STATIC,Modifier.FINAL))) {
                            for(int i=0;i<site.parameters.size();i++)if(returned==site.parameters.get(i))
                                site.fieldIdentity=tuple(field.getSimpleName().toString(),jvmTypeDescriptor(field.asType()),Integer.toString(i),"PUBLIC_JAVAC_EXACT_FIELD_PARAMETER_IDENTITY_V1");
                        }
                    }
                    final Set<Element> captures=Collections.newSetFromMap(new IdentityHashMap<>());final boolean[] self={false},nested={false};
                    new TreePathScanner<Void,Void>(){
                        @Override public Void visitClass(ClassTree n,Void v){nested[0]=true;return null;}
                        @Override public Void visitLambdaExpression(LambdaExpressionTree n,Void v){nested[0]=true;return null;}
                        @Override public Void visitIdentifier(IdentifierTree n,Void v){Element e=trees.getElement(getCurrentPath());if(n.getName().contentEquals("this")||n.getName().contentEquals("super"))self[0]=true;
                            if(e!=null){if(e.getKind()==ElementKind.FIELD||e.getKind()==ElementKind.METHOD){if(!e.getModifiers().contains(Modifier.STATIC))self[0]=true;}
                                if(Set.of(ElementKind.PARAMETER,ElementKind.LOCAL_VARIABLE,ElementKind.EXCEPTION_PARAMETER,ElementKind.RESOURCE_VARIABLE).contains(e.getKind())){
                                    TreePath declaration=trees.getPath(e);long at=declaration==null?-1:positions.getStartPosition(declaration.getCompilationUnit(),declaration.getLeaf());
                                    if(declaration==null||declaration.getCompilationUnit()!=unit||at<a||at>=b)captures.add(e);
                                }}return super.visitIdentifier(n,v);}
                    }.scan(bodyPath,null);
                    List<Element> ordered=new ArrayList<>(captures);ordered.sort(Comparator.comparing(e->{TreePath p=trees.getPath(e);return p==null?"":p.getCompilationUnit().getSourceFile().toUri()+":"+String.format(Locale.ROOT,"%020d",positions.getStartPosition(p.getCompilationUnit(),p.getLeaf()));}));
                    List<String> capRows=new ArrayList<>();index=0;
                    for(Element e:ordered){TreePath p=trees.getPath(e);if(p==null){unsupported(site,"CAPTURE_DECLARATION_UNAVAILABLE");return;}CompilationUnitTree u=p.getCompilationUnit();long ca=positions.getStartPosition(u,p.getLeaf()),cb=positions.getEndPosition(u,p.getLeaf());String text;try{text=u.getSourceFile().getCharContent(true).toString();}catch(IOException error){throw new UncheckedIOException(error);}if(ca<0||cb<=ca||cb>text.length()){unsupported(site,"CAPTURE_SOURCE_UNAVAILABLE");return;}
                        capRows.add(tuple(Integer.toString(index++),Long.toString(ca),Long.toString(cb),text.substring((int)ca,(int)cb),e.getSimpleName().toString(),describeTypeSelection(e.asType()),jvmTypeDescriptor(e.asType()),e.getKind().name(),modifiers(e),u.getSourceFile().toUri().toString()));}
                    r[32]=String.join("\n",capRows);r[33]=Boolean.toString(self[0]);
                    // Independent original Java return-conversion facts. No GEN
                    // observation can infer these from a physical Object result.
                    TypeMirror result=site.ground.getReturnType();
                    if(result.getKind()==TypeKind.VOID)r[50]=tuple("VOID_DISCARD",describeTypeSelection(result),"V","","PUBLIC_JAVAC_LAMBDA_RETURN_V1");
                    else if(Set.of(TypeKind.DECLARED,TypeKind.ARRAY,TypeKind.TYPEVAR).contains(result.getKind())) {
                        List<String> returns=new ArrayList<>();final boolean[] validReturn={true};
                        class ReturnFacts {
                            void add(ExpressionTree value,TreePath path) {
                                if(value==null){validReturn[0]=false;return;}
                                TypeMirror actual=trees.getTypeMirror(path);
                                if(actual==null||!Set.of(TypeKind.DECLARED,TypeKind.ARRAY,TypeKind.TYPEVAR,TypeKind.NULL).contains(actual.getKind())||!types.isAssignable(actual,result)){validReturn[0]=false;return;}
                                long ra=positions.getStartPosition(unit,value),rb=positions.getEndPosition(unit,value);
                                if(ra<ba||rb<=ra||rb>bb){validReturn[0]=false;return;}
                                String conversion=actual.getKind()==TypeKind.NULL?"NULL_REFERENCE":types.isSameType(actual,result)?"IDENTITY":"REFERENCE_WIDEN";
                                if(!conversion.equals("NULL_REFERENCE")&&!types.isSubtype(actual,result)){validReturn[0]=false;return;}
                                returns.add(tuple(Long.toString(ra),Long.toString(rb),source.substring((int)ra,(int)rb),describeTypeSelection(actual),jvmTypeDescriptor(actual),conversion,
                                    actual.getKind()==TypeKind.NULL?"":describeTypeSelection(types.erasure(actual))));
                            }
                        }
                        ReturnFacts facts=new ReturnFacts();
                        if(site.body instanceof ExpressionTree)facts.add((ExpressionTree)site.body,bodyPath);
                        else new TreePathScanner<Void,Void>() {
                            @Override public Void visitReturn(ReturnTree node,Void v){facts.add(node.getExpression(),node.getExpression()==null?getCurrentPath():new TreePath(getCurrentPath(),node.getExpression()));return null;}
                            @Override public Void visitLambdaExpression(LambdaExpressionTree node,Void v){return null;}
                            @Override public Void visitClass(ClassTree node,Void v){return null;}
                        }.scan(bodyPath,null);
                        if(validReturn[0])r[50]=tuple("REFERENCE_TRANSPORT",describeTypeSelection(result),jvmTypeDescriptor(result),String.join("\n",returns),"PUBLIC_JAVAC_LAMBDA_RETURN_AND_OPERAND_ERASURE_V2");
                    }

                    if(c==null||site.owner==null||unrepresentedOperatorOwner(site.owner))unsupported(site,"UNREPRESENTED_FUNCTIONAL_CONTEXT");
                    else if(nested[0])unsupported(site,"NESTED_FUNCTIONAL_BODY_FRONTIER");
                    else if(!captures.isEmpty()||self[0])unsupported(site,"CAPTURING_LAMBDA_FRONTIER");
                    else if(!sam.getTypeParameters().isEmpty()||!sam.getModifiers().contains(Modifier.PUBLIC)||samOwner.getKind()!=ElementKind.INTERFACE||targetOwner.getKind()!=ElementKind.INTERFACE)unsupported(site,"SAM_PROFILE_FRONTIER");
                    else {
                        boolean genericGround=containsTypeVariable(target)||containsTypeVariable(site.ground.getReturnType());
                        for(TypeMirror parameter:site.ground.getParameterTypes())genericGround|=containsTypeVariable(parameter);
                        if(genericGround){
                            Element method=null;for(TreePath p=getCurrentPath().getParentPath();p!=null;p=p.getParentPath())if(p.getLeaf() instanceof MethodTree){method=trees.getElement(p);break;}
                            boolean permitted=c!=null&&c.kind.equals("METHOD")&&method!=null&&methodVariables(target,method)&&methodVariables(site.ground.getReturnType(),method);
                            for(TypeMirror parameter:site.ground.getParameterTypes())permitted&=methodVariables(parameter,method);
                            if(!permitted)unsupported(site,"GENERIC_GROUND_SAM_FRONTIER");
                        }
                    }
                }
                @Override public Void visitLambdaExpression(LambdaExpressionTree node,Void v){functional(node,true);return super.visitLambdaExpression(node,v);}
                @Override public Void visitMemberReference(MemberReferenceTree node,Void v){functional(node,false);return super.visitMemberReference(node,v);}
            }.scan(unit,null);
        }
        @Override public void finished(TaskEvent event){}
        @Override public void started(TaskEvent event){
            if(event.getKind()!=TaskEvent.Kind.GENERATE)return;TypeElement owner=event.getTypeElement();ClassTree root=uses.roots.get(owner);CompilationUnitTree unit=uses.units.get(owner);if(root==null)return;
            if(!generated.add(owner)){for(Site site:sites)if(site.owner==owner)unsupported(site,"REPEATED_FUNCTIONAL_CLASS_GENERATE");return;}
            final boolean[] opaque={false};
            new TreePathScanner<Void,Void>(){
                ExecutableElement method;
                @Override public Void visitClass(ClassTree node,Void v){return node==root?super.visitClass(node,v):null;}
                @Override public Void visitMethod(MethodTree node,Void v){ExecutableElement old=method;Element e=trees.getElement(getCurrentPath());method=e instanceof ExecutableElement?(ExecutableElement)e:null;try{return super.visitMethod(node,v);}finally{method=old;}}
                @Override public Void scan(Tree node,Void v){if(node==null)return null;if(!uses.publicGenerateExpression(node)){opaque[0]=true;return null;}
                    for(Site site:sites)if(site.owner==owner&&site.body==node&&site.tree instanceof LambdaExpressionTree){site.observations++;String[] r=site.row;r[41]=Integer.toString(site.observations);r[44]=task.getElements().getBinaryName(owner).toString();
                        if(method!=null){r[36]=task.getElements().getBinaryName((TypeElement)method.getEnclosingElement()).toString();r[37]=method.getSimpleName().toString();r[38]=site.scan.descriptorOf((ExecutableType)method.asType());r[39]=site.scan.modifiers(method);List<String> params=new ArrayList<>();for(VariableElement p:method.getParameters())params.add(site.scan.jvmTypeDescriptor(p.asType()));r[40]=String.join("\n",params);}
                        if(site.observations!=1)unsupported(site,"REPEATED_FUNCTIONAL_BODY_IDENTITY");
                        else if(!r[43].equals("MISSING_ORIGINAL_BODY_GENERATE_JOIN")){}
                        else if(method==null||!method.getModifiers().contains(Modifier.STATIC)||method.getEnclosingElement()!=owner)unsupported(site,"NONSTATIC_OR_MISSING_IMPLEMENTATION");
                        else {
                            boolean positions=site.ground!=null&&site.parameters.size()==site.ground.getParameterTypes().size()&&method.getParameters().size()==site.parameters.size()&&r[38].equals(r[26]);
                            for(int i=0;positions&&i<site.parameters.size();i++)positions=site.scan.types.isSameType(site.parameters.get(i).asType(),site.ground.getParameterTypes().get(i))&&site.scan.jvmTypeDescriptor(site.parameters.get(i).asType()).equals(site.scan.jvmTypeDescriptor(method.getParameters().get(i).asType()));
                            if(!positions)unsupported(site,"FUNCTIONAL_PARAMETER_POSITION_FRONTIER");else{r[42]="POSITIVE";r[43]="";r[46]="PUBLIC_JAVAC_LAMBDA_PARAMETER_POSITION_V1";}
                        }
                    }return super.scan(node,v);}
                @Override public Void visitOther(Tree node,Void v){opaque[0]=true;return null;}
            }.scan(new TreePath(new TreePath(unit),root),null);
            if(opaque[0])for(Site site:sites)if(site.owner==owner){site.row[49]="true";unsupported(site,"OPAQUE_FUNCTIONAL_GENERATE_SUBTREE");}
        }
        void emit(CaptureManager manager,int errors)throws Exception {
            int referenceCount=0,selectedReferenceCount=0;
            for(Site site:sites){
                String[] row=site.row;
                if(errors==0 && site.observations==0 && generated.contains(site.owner)
                    && row[43].equals("MISSING_ORIGINAL_BODY_GENERATE_JOIN") && row[49].equals("false")
                    && !site.fieldIdentity.isEmpty() && !row[50].isEmpty()) {
                    row=Arrays.copyOf(row,52);row[42]="FIELD_IDENTITY_CANDIDATE";row[43]="";
                    row[36]=site.scan.elements.getBinaryName(site.owner).toString();row[38]=row[26];
                    List<String> params=new ArrayList<>();for(VariableElement parameter:site.parameters)params.add(site.scan.jvmTypeDescriptor(parameter.asType()));
                    row[40]=String.join("\n",params);row[44]=row[36];
                    row[45]="PUBLIC_JAVAC_STATIC_FIELD_IDENTITY_V1";row[46]="PUBLIC_JAVAC_ORIGINAL_PARAMETER_IDENTITY_V1";row[51]=site.fieldIdentity;
                }
                record("FUNCTIONAL_SELECTION_V1",row);
                if(site.reference!=null){record("FUNCTIONAL_REFERENCE_SELECTION_V2",site.reference);referenceCount++;if(site.reference[24].equals("SELECTED"))selectedReferenceCount++;}
            }
            record("FUNCTIONAL_REFERENCE_EPOCH_V1",Integer.toString(referenceCount),Integer.toString(selectedReferenceCount),Integer.toString(referenceCount-selectedReferenceCount),"PUBLIC_JAVAC_ORIGINAL_METHOD_REFERENCE_EPOCH_V1");
            for(Map.Entry<String,ByteArrayOutputStream> entry:manager.generated.entrySet()){byte[] bytes=entry.getValue().toByteArray();record("FUNCTIONAL_CLASS_BYTES_V1",entry.getKey(),sha(bytes),Base64.getEncoder().encodeToString(bytes));}
            record("FUNCTIONAL_EPOCH_V1",Integer.toString(sites.size()),Integer.toString(manager.generated.size()),Integer.toString(errors),"PUBLIC_JAVAC_FUNCTIONAL_EPOCH_V1");
        }
    }

    // Prototype: public API only; receipts are additional, never legacy rows.
    static final class ResultUses implements TaskListener {
        final JavacTask task; final Trees trees; Iterations iterations; Functionals functionals;
        final IdentityHashMap<Tree,Boolean> originals=new IdentityHashMap<>();
        final IdentityHashMap<TypeElement,ClassTree> roots=new IdentityHashMap<>();
        final IdentityHashMap<TypeElement,CompilationUnitTree> units=new IdentityHashMap<>();
        final IdentityHashMap<TypeElement,String[]> sourceTargetFacts=new IdentityHashMap<>();
        final IdentityHashMap<Tree,Call> calls=new IdentityHashMap<>();
        final List<Call> ordered=new ArrayList<>();
        final Set<TypeElement> generated=Collections.newSetFromMap(new IdentityHashMap<>());
        ResultUses(JavacTask task,Trees trees){this.task=task;this.trees=trees;}
        static final class Call {
            final CompilationUnitTree unit;final Scan scan;final TypeElement eventOwner;final String[] prefix;
            Iterations.Loop iterationConsumer; Call varargConsumer; Functionals.Site lambdaConsumer; int varargArgument=-1;
            MethodInvocationTree node; List<ExpressionTree> originalArguments=List.of(); int expandedFixed=-1;String expandedArrayDescriptor="";NewArrayTree expandedArray;
            final boolean reference; int observations;String status="UNSUPPORTED",reason="MISSING_GENERATE_OBSERVATION",tape="",event="";
            Call(CompilationUnitTree u,Scan s,TypeElement owner,String[] p,boolean ref){unit=u;scan=s;eventOwner=owner;prefix=p;reference=ref;}
        }
        void capture(CompilationUnitTree unit)throws IOException {
            Scan scan=new Scan(trees,task.getElements(),task.getTypes(),unit) {
                @Override public Void scan(Tree node,Void v){if(node!=null)originals.put(node,true);return super.scan(node,v);}
                @Override public Void visitClass(ClassTree node,Void v){Element e=trees.getElement(getCurrentPath());if(e instanceof TypeElement){roots.put((TypeElement)e,node);units.put((TypeElement)e,unit);
                    TypeElement type=(TypeElement)e;long start=positions.getStartPosition(unit,node),end=positions.getEndPosition(unit,node);
                    sourceTargetFacts.put(type,new String[]{elements.getBinaryName(type).toString(),type.getQualifiedName().toString(),elements.getModuleOf(type).getQualifiedName().toString(),type.getNestingKind().name(),type.getEnclosingElement() instanceof TypeElement?elements.getBinaryName((TypeElement)type.getEnclosingElement()).toString():"",Boolean.toString(type.getModifiers().contains(Modifier.PUBLIC)),unit.getSourceFile().toUri().toString(),Long.toString(start),Long.toString(end),start>=0&&end>=start?source.substring((int)start,(int)end):""});}return super.visitClass(node,v);}
                @Override public Void visitMethodInvocation(MethodInvocationTree node,Void v){
                    Element e=trees.getElement(getCurrentPath());ExecutableContext c=executableContext(node);
                    if(e instanceof ExecutableElement && e.getKind()==ElementKind.METHOD && c!=null){
                        TypeElement lexical=null;for(TreePath p=getCurrentPath();p!=null;p=p.getParentPath())if(p.getLeaf() instanceof ClassTree){Element owner=trees.getElement(p);if(owner instanceof TypeElement)lexical=(TypeElement)owner;break;}
                        ExecutableElement method=(ExecutableElement)e;
                        TypeMirror actual=trees.getTypeMirror(getCurrentPath());
                        Tree select=node.getMethodSelect();TypeMirror chosen=trees.getTypeMirror(new TreePath(getCurrentPath(),select));
                        long a=positions.getStartPosition(unit,node),b=positions.getEndPosition(unit,node);
                        TypeElement targetOwner=(TypeElement)method.getEnclosingElement();
                        String mode=method.getModifiers().contains(Modifier.STATIC)?"STATIC":targetOwner.getKind().isInterface()?"INTERFACE":"VIRTUAL";
                        Tree receiver=node.getMethodSelect() instanceof MemberSelectTree?((MemberSelectTree)node.getMethodSelect()).getExpression():null;
                        if(!method.getModifiers().contains(Modifier.STATIC)&&(method.getModifiers().contains(Modifier.PRIVATE)||receiver instanceof IdentifierTree&&((IdentifierTree)receiver).getName().contentEquals("super")||receiver instanceof MemberSelectTree&&((MemberSelectTree)receiver).getIdentifier().contentEquals("super")))mode="SPECIAL";
                        String[] prefix={unit.getSourceFile().toUri().toString(),c.kind,Long.toString(c.start),Long.toString(c.end),source.substring((int)c.start,(int)c.end),c.name,
                            Long.toString(c.ownerStart),Long.toString(c.ownerEnd),source.substring((int)c.ownerStart,(int)c.ownerEnd),elements.getBinaryName(c.owner).toString(),
                            Long.toString(a),Long.toString(b),source.substring((int)a,(int)b),method.getSimpleName().toString(),
                            descriptorOf((ExecutableType)types.erasure(method.asType())),chosen instanceof ExecutableType?descriptorOf((ExecutableType)chosen):"",jvmTypeDescriptor(actual),describeTypeSelection(actual),
                            lexical==null?"":elements.getBinaryName(lexical).toString(),elements.getBinaryName(targetOwner).toString(),elements.getModuleOf(targetOwner).getQualifiedName().toString(),trees.getPath(targetOwner)==null?"CLASS":"SOURCE",mode};
                        Call call=new Call(unit,this,lexical,prefix,jvmTypeDescriptor(actual).startsWith("L")||jvmTypeDescriptor(actual).startsWith("["));
                        call.node=node;call.originalArguments=new ArrayList<>(node.getArguments());
                        if(method.isVarArgs()&&chosen instanceof ExecutableType){List<? extends TypeMirror> formals=((ExecutableType)chosen).getParameterTypes();
                            if(!formals.isEmpty()&&formals.get(formals.size()-1).getKind()==TypeKind.ARRAY){TypeMirror array=formals.get(formals.size()-1);List<? extends ExpressionTree> arguments=node.getArguments();
                                if(arguments.size()!=formals.size()||!types.isAssignable(trees.getTypeMirror(new TreePath(getCurrentPath(),arguments.get(arguments.size()-1))),array)){
                                    call.expandedFixed=formals.size()-1;call.expandedArrayDescriptor=jvmTypeDescriptor(array);
                                }
                            }
                        }
                        calls.put(node,call);ordered.add(call);
                    }
                    return super.visitMethodInvocation(node,v);
                }
            };
            scan.scan(unit,null);
        }
        String target(TypeMirror mirror,Scan scan){
            if(mirror==null||mirror.getKind()==TypeKind.INTERSECTION)throw new IllegalArgumentException("UNSUPPORTED_CAST_TARGET");
            TypeMirror erased=task.getTypes().erasure(mirror),component=erased;int depth=0;
            while(component.getKind()==TypeKind.ARRAY){depth++;component=((ArrayType)component).getComponentType();}
            String binary="",canonical="",module="",origin="PRIMITIVE",nesting="",enclosing="",publicFlag="false",uri="",start="",end="",text="";
            if(component instanceof DeclaredType){
                TypeElement type=(TypeElement)((DeclaredType)component).asElement();String[] original=sourceTargetFacts.get(type);
                if(original!=null){binary=original[0];canonical=original[1];module=original[2];nesting=original[3];enclosing=original[4];publicFlag=original[5];uri=original[6];start=original[7];end=original[8];text=original[9];origin="SOURCE";}
                else {binary=task.getElements().getBinaryName(type).toString();canonical=type.getQualifiedName().toString();module=task.getElements().getModuleOf(type).getQualifiedName().toString();origin="CLASS";nesting=type.getNestingKind().name();enclosing=type.getEnclosingElement() instanceof TypeElement?task.getElements().getBinaryName((TypeElement)type.getEnclosingElement()).toString():"";publicFlag=Boolean.toString(type.getModifiers().contains(Modifier.PUBLIC));}
            }else if(!component.getKind().isPrimitive()||depth==0)throw new IllegalArgumentException("UNSUPPORTED_CAST_TARGET");
            StringJoiner row=new StringJoiner("\t");row.add("ERASED_TARGET_V2");
            for(String field:List.of(scan.jvmTypeDescriptor(erased),binary,canonical,module,origin,nesting,enclosing,Integer.toString(depth),publicFlag,uri,start,end,text))row.add(Base64.getEncoder().encodeToString(field.getBytes(StandardCharsets.UTF_8)));
            return row.toString();
        }
        // Public structural interfaces only. ExpressionTree is a marker and
        // does not itself promise that a lowered implementation node accepts
        // the public TreeScanner visitor.
        boolean publicGenerateExpression(Tree node) {
            return !(node instanceof ExpressionTree)
                ||node instanceof AnnotatedTypeTree||node instanceof AnnotationTree
                ||node instanceof ArrayAccessTree||node instanceof ArrayTypeTree
                ||node instanceof AssignmentTree||node instanceof BinaryTree
                ||node instanceof CompoundAssignmentTree||node instanceof ConditionalExpressionTree
                ||node instanceof ErroneousTree||node instanceof IdentifierTree
                ||node instanceof InstanceOfTree||node instanceof IntersectionTypeTree
                ||node instanceof LambdaExpressionTree||node instanceof LiteralTree
                ||node instanceof MemberReferenceTree||node instanceof MemberSelectTree
                ||node instanceof MethodInvocationTree||node instanceof NewArrayTree
                ||node instanceof NewClassTree||node instanceof ParameterizedTypeTree
                ||node instanceof ParenthesizedTree||node instanceof PrimitiveTypeTree
                ||node instanceof SwitchExpressionTree||node instanceof TypeCastTree
                ||node instanceof UnaryTree||node instanceof UnionTypeTree||node instanceof WildcardTree;
        }
        Tree strippedVarargRoot(Tree node){while(true){if(node instanceof ParenthesizedTree){node=((ParenthesizedTree)node).getExpression();continue;}if(node instanceof TypeCastTree&&!originals.containsKey(node)){node=((TypeCastTree)node).getExpression();continue;}return node;}}
        void observeExpandedArray(Call call,List<Tree> parents){
            if(call.expandedFixed<0||call.eventOwner==null||call.scan.unrepresentedOperatorOwner(call.eventOwner))return;
            List<? extends ExpressionTree> arguments=call.node.getArguments();
            if(arguments.size()!=call.expandedFixed+1||!(arguments.get(call.expandedFixed) instanceof NewArrayTree))return;
            NewArrayTree array=(NewArrayTree)arguments.get(call.expandedFixed);if(originals.containsKey(array)||array.getInitializers()==null
                ||array.getInitializers().size()!=call.originalArguments.size()-call.expandedFixed)return;
            TreePath path=new TreePath(call.unit);for(Tree parent:parents)if(parent!=call.unit)path=new TreePath(path,parent);path=new TreePath(path,call.node);
            TypeMirror type=trees.getTypeMirror(new TreePath(path,array));if(type==null||type.getKind()!=TypeKind.ARRAY||!call.scan.jvmTypeDescriptor(type).equals(call.expandedArrayDescriptor))return;
            for(int i=0;i<call.expandedFixed;i++)if(strippedVarargRoot(arguments.get(i))!=strippedVarargRoot(call.originalArguments.get(i)))return;
            for(int i=call.expandedFixed;i<call.originalArguments.size();i++)if(strippedVarargRoot(array.getInitializers().get(i-call.expandedFixed))!=strippedVarargRoot(call.originalArguments.get(i)))return;
            call.expandedArray=array;
        }
        Call varargConsumer(Call child,Tree parent){Call found=null;
            if(!(parent instanceof NewArrayTree))return null;
            for(Call outer:ordered)if(outer.expandedArray==parent&&outer.eventOwner==child.eventOwner){
                for(int i=outer.expandedFixed;i<outer.originalArguments.size();i++){
                    if(strippedVarargRoot(outer.originalArguments.get(i))==child.node
                        &&strippedVarargRoot(outer.expandedArray.getInitializers().get(i-outer.expandedFixed))==child.node){
                        if(found!=null)return null;found=outer;child.varargArgument=i;
                    }
                }
            }return found;
        }
        Functionals.Site lambdaReturnConsumer(Call call,Tree parent,List<Tree> parents) {
            if(functionals==null||!(parent instanceof ReturnTree)||originals.containsKey(parent)
                ||strippedVarargRoot(((ReturnTree)parent).getExpression())!=call.node)return null;
            Functionals.Site found=null;
            for(Functionals.Site site:functionals.sites) {
                if(site.owner!=call.eventOwner||site.body!=call.node||!(site.tree instanceof LambdaExpressionTree)
                    ||!site.row[17].equals("EXPRESSION")||!site.row[42].equals("POSITIVE")||site.observations!=1
                    ||site.ground==null||site.ground.getReturnType().getKind()==TypeKind.VOID||site.row[50].isEmpty())continue;
                boolean same=true;for(int i=0;i<10;i++)same&=site.row[i].equals(call.prefix[i]);
                if(!same)continue;
                ExecutableElement implementation=null;
                for(int i=parents.size()-1;i>=0;i--)if(parents.get(i) instanceof MethodTree) {
                    TreePath path=new TreePath(call.unit);for(int j=0;j<=i;j++)if(parents.get(j)!=call.unit)path=new TreePath(path,parents.get(j));
                    Element element=trees.getElement(path);if(element instanceof ExecutableElement)implementation=(ExecutableElement)element;break;
                }
                if(implementation==null||!implementation.getModifiers().contains(Modifier.STATIC)
                    ||!implementation.getSimpleName().contentEquals(site.row[37])
                    ||!call.scan.descriptorOf((ExecutableType)implementation.asType()).equals(site.row[38])
                    ||!task.getElements().getBinaryName((TypeElement)implementation.getEnclosingElement()).contentEquals(site.row[36]))continue;
                if(found!=null)return null;found=site;
            }return found;
        }
        @Override public void started(TaskEvent event){if(event.getKind()!=TaskEvent.Kind.GENERATE)return;
            TypeElement owner=event.getTypeElement();ClassTree root=roots.get(owner);if(root==null)return;
            if(!generated.add(owner)){for(Call c:ordered)if(c.eventOwner==owner){c.status="UNSUPPORTED";c.reason="REPEATED_CLASS_GENERATE";}return;}
            CompilationUnitTree unit=units.get(owner);
            final boolean[] nonPublicSubtree={false};
            new TreeScanner<Void,List<Tree>>() {
                @Override public Void visitClass(ClassTree node,List<Tree> parents){return node==root?super.visitClass(node,parents):null;}
                @Override public Void scan(Tree node,List<Tree> parents){if(node==null)return null;
                    if(!publicGenerateExpression(node)){nonPublicSubtree[0]=true;return null;}
                    Call call=calls.get(node);
                    if(call!=null && call.eventOwner==owner){
                        call.observations++;call.event=task.getElements().getBinaryName(owner).toString();
                        if(call.observations==1)observeExpandedArray(call,parents);
                        try {
                            if(call.observations!=1)throw new IllegalArgumentException("REPEATED_CALL_IDENTITY");
                            if(!call.reference)throw new IllegalArgumentException("PRIMITIVE_RESULT_NOT_SUPPORTED");
                            List<String> tape=new ArrayList<>(); boolean boundary=false;
                            for(int i=parents.size()-1;i>=0;i--){Tree parent=parents.get(i);
                                if(parent instanceof ParenthesizedTree)continue;
                                if(parent instanceof TypeCastTree){
                                    TypeCastTree cast=(TypeCastTree)parent;
                                    if(originals.containsKey(parent)){
                                        if(cast.getType().getKind()==Tree.Kind.INTERSECTION_TYPE)throw new IllegalArgumentException("EXPLICIT_INTERSECTION_FRONTIER");
                                        boundary=true;break;
                                    }
                                    TreePath path=new TreePath(unit);for(int j=0;j<=i;j++)if(parents.get(j)!=unit)path=new TreePath(path,parents.get(j));
                                    TypeMirror mirror=trees.getTypeMirror(new TreePath(path,cast.getType()));
                                    if(mirror==null||mirror.getKind().isPrimitive())throw new IllegalArgumentException("PRIMITIVE_COMPLETION_FRONTIER");
                                    tape.add(target(mirror,call.scan));continue;
                                }
                                if(!originals.containsKey(parent)){Iterations.Loop loop=iterations==null?null:iterations.consumer(node,parent);Call outer=varargConsumer(call,parent);Functionals.Site lambda=lambdaReturnConsumer(call,parent,parents);int matches=(loop==null?0:1)+(outer==null?0:1)+(lambda==null?0:1);if(matches==0)throw new IllegalArgumentException("SYNTHETIC_CONSUMER_FRONTIER");if(matches!=1)throw new IllegalArgumentException("AMBIGUOUS_DERIVED_CONSUMER");call.iterationConsumer=loop;call.varargConsumer=outer;call.lambdaConsumer=lambda;boundary=true;break;}
                                boundary=true;break;
                            }
                            if(!boundary)throw new IllegalArgumentException("MISSING_ORIGINAL_CONSUMER");
                            call.tape=String.join("\n",tape);call.status=tape.isEmpty()?"POSITIVE_NO_CHECK":"POSITIVE_REFERENCE_TAPE";call.reason="";
                        }catch(RuntimeException unsupported){call.status="UNSUPPORTED";call.reason=unsupported.getMessage()==null?unsupported.getClass().getName():unsupported.getMessage();call.tape="";}
                    }
                    List<Tree> next=new ArrayList<>(parents);next.add(node);return super.scan(node,next);
                }
            }.scan(root,List.of());
            if(nonPublicSubtree[0]){
                for(Call call:ordered)if(call.eventOwner==owner){
                    call.status="UNSUPPORTED";call.reason="NON_PUBLIC_GENERATE_SUBTREE";call.tape="";
                }
            }
        }
        @Override public void finished(TaskEvent event){}
        void emit(){for(Call call:ordered){
            if(call.status.startsWith("POSITIVE")&&call.varargConsumer!=null
                &&(call.varargConsumer.observations!=1||call.varargConsumer.expandedArray==null)){
                call.status="UNSUPPORTED";call.reason="VARARG_CONSUMER_IDENTITY_FRONTIER";call.tape="";call.varargConsumer=null;
            }
            if(call.status.startsWith("POSITIVE")&&call.lambdaConsumer!=null
                &&(!call.lambdaConsumer.row[42].equals("POSITIVE")||call.lambdaConsumer.observations!=1)){
                call.status="UNSUPPORTED";call.reason="LAMBDA_RETURN_CONSUMER_IDENTITY_FRONTIER";call.tape="";call.lambdaConsumer=null;
            }
            List<String> row=new ArrayList<>(Arrays.asList(call.prefix));String proof="PUBLIC_JAVAC_STARTED_GENERATE_IDENTITY_V1";
            if(call.status.startsWith("POSITIVE")){if(call.iterationConsumer!=null)proof="PUBLIC_JAVAC_STARTED_GENERATE_ITERATION_IDENTITY_V1";else if(call.varargConsumer!=null)proof="PUBLIC_JAVAC_STARTED_GENERATE_VARARG_IDENTITY_V1";else if(call.lambdaConsumer!=null)proof="PUBLIC_JAVAC_STARTED_GENERATE_LAMBDA_RETURN_IDENTITY_V1";}
            row.addAll(List.of(call.event,call.status,call.reason,Integer.toString(call.observations),call.tape,proof));record("EXECUTABLE_RESULT_USE_V1",row.toArray(new String[0]));
            if(call.status.startsWith("POSITIVE")&&call.lambdaConsumer!=null){String[] lambda=call.lambdaConsumer.row;List<String> sidecar=new ArrayList<>(Arrays.asList(call.prefix));sidecar.addAll(Arrays.asList(lambda[11],lambda[12],lambda[13],lambda[36],lambda[37],lambda[38],"EXACT_ORIGINAL_LAMBDA_RETURN_CALL_V1"));record("RESULT_USE_LAMBDA_RETURN_CONSUMER_V1",sidecar.toArray(new String[0]));}
            if(call.status.startsWith("POSITIVE")&&call.varargConsumer!=null){Call outer=call.varargConsumer;List<String> sidecar=new ArrayList<>(Arrays.asList(call.prefix));sidecar.addAll(Arrays.asList(outer.prefix[10],outer.prefix[11],outer.prefix[12],Integer.toString(call.varargArgument),Integer.toString(outer.expandedFixed),outer.expandedArrayDescriptor,"EXACT_ORIGINAL_EXPANDED_METHOD_ARGUMENT_V1"));record("RESULT_USE_VARARG_CONSUMER_V1",sidecar.toArray(new String[0]));}
        }}
    }

    /** Declaration-only ConstantValue census. No synthetic reads or source execution. */
    static final class DeclaredFieldConstants {
        static final String PROOF="PUBLIC_JAVAC_DECLARED_FIELD_CONSTANT_V1";
        static final class Site {
            final CompilationUnitTree unit; final VariableTree variable; final ClassTree owner;
            final long oa,ob,fa,fb,ia,ib; final String text;
            Site(CompilationUnitTree u,VariableTree v,ClassTree o,Trees trees) throws IOException {
                unit=u;variable=v;owner=o;text=u.getSourceFile().getCharContent(true).toString();
                SourcePositions p=trees.getSourcePositions();oa=p.getStartPosition(u,o);ob=p.getEndPosition(u,o);
                fa=p.getStartPosition(u,v);fb=p.getEndPosition(u,v);
                ia=v.getInitializer()==null?-1:p.getStartPosition(u,v.getInitializer());
                ib=v.getInitializer()==null?-1:p.getEndPosition(u,v.getInitializer());
                if(oa<0||ob<=oa||fa<oa||fb<=fa||fb>ob||ob>text.length())
                    throw new IllegalStateException("original declared field has no exact owner/declaration span");
            }
        }
        final List<Site> sites=new ArrayList<>();
        final LinkedHashMap<String,Integer> counts=new LinkedHashMap<>();
        void capture(List<CompilationUnitTree> units,Trees trees) {
            for(CompilationUnitTree unit:units) {
                counts.put(unit.getSourceFile().toUri().toString(),0);
                new TreePathScanner<Void,Void>() {
                    @Override public Void visitVariable(VariableTree variable,Void unused) {
                        TreePath parent=getCurrentPath().getParentPath();
                        if(parent!=null&&parent.getLeaf() instanceof ClassTree) {
                            try {sites.add(new Site(unit,variable,(ClassTree)parent.getLeaf(),trees));}
                            catch(IOException error){throw new UncheckedIOException(error);}
                        }
                        return super.visitVariable(variable,unused);
                    }
                }.scan(unit,null);
            }
        }
        void emit(Trees trees,Elements elements,Types types) throws IOException {
            Set<String> seen=new HashSet<>();
            for(Site site:sites) {
                Element declaration=trees.getElement(TreePath.getPath(site.unit,site.variable));
                Element enclosing=trees.getElement(TreePath.getPath(site.unit,site.owner));
                if(!(declaration instanceof VariableElement)||!(enclosing instanceof TypeElement)
                    ||declaration.getEnclosingElement()!=enclosing
                    ||!Set.of(ElementKind.FIELD,ElementKind.ENUM_CONSTANT).contains(declaration.getKind()))
                    throw new IllegalStateException("original declared field did not resolve exactly");
                VariableElement field=(VariableElement)declaration;TypeElement owner=(TypeElement)enclosing;
                String uri=site.unit.getSourceFile().toUri().toString(),name=field.getSimpleName().toString();
                String key=uri+"\t"+site.oa+"\t"+site.ob+"\t"+site.fa+"\t"+site.fb+"\t"+name;
                if(!seen.add(key))throw new IllegalStateException("duplicate original declared field");
                String sourceKind=field.getKind()==ElementKind.ENUM_CONSTANT?"ENUM_CONSTANT":"EXPLICIT_FIELD";
                if(owner.getKind()==ElementKind.RECORD&&owner.getRecordComponents().stream()
                    .anyMatch(component->component.getSimpleName().contentEquals(name)))sourceKind="RECORD_COMPONENT_FIELD";
                boolean originalInitializer=site.ia>=site.fa&&site.ib>site.ia&&site.ib<=site.fb;
                if(site.variable.getInitializer()!=null&&!originalInitializer&&field.getKind()!=ElementKind.ENUM_CONSTANT)
                    throw new IllegalStateException("original declared field has no exact initializer span");
                // Enum NewClassTree is compiler construction syntax, not an invented source initializer.
                Scan scan=new Scan(trees,elements,types,site.unit);Object constant=field.getConstantValue();
                String descriptor=scan.jvmTypeDescriptor(field.asType());
                String kind=constant==null?"NONE":constant instanceof String?"STRING":descriptor;
                record("DECLARED_FIELD_CONSTANT_V1",uri,Long.toString(site.oa),Long.toString(site.ob),
                    site.text.substring((int)site.oa,(int)site.ob),elements.getBinaryName(owner).toString(),
                    owner.getQualifiedName().toString(),owner.getNestingKind().name(),owner.getKind().name(),
                    Long.toString(site.fa),Long.toString(site.fb),site.text.substring((int)site.fa,(int)site.fb),
                    name,descriptor,scan.modifiers(field),field.getKind().name(),sourceKind,
                    !originalInitializer?"":Long.toString(site.ia),!originalInitializer?"":Long.toString(site.ib),
                    !originalInitializer?"":site.text.substring((int)site.ia,(int)site.ib),kind,scan.constantPayload(constant),PROOF);
                counts.put(uri,counts.get(uri)+1);
            }
            StringJoiner census=new StringJoiner("\n");
            for(Map.Entry<String,Integer> count:counts.entrySet())census.add(count.getKey()+"\t"+count.getValue());
            record("DECLARED_FIELD_CONSTANT_EPOCH_V1",Integer.toString(counts.size()),Integer.toString(sites.size()),
                "0",census.toString(),PROOF);
        }
    }

    public static void main(String[] args) throws Exception {
        if(args.length!=2&&(args.length!=3||!args[2].equals("--jvm-result-use-v1")))throw new IOException("invalid owned analysis arguments");
        boolean resultUse=args.length==3;
        jvmExecutableProfile=resultUse;constructorArguments.clear();
        boolean perSource=args[0].equals("--per-source-v2");
        String managerEncoding=perSource?"UTF-8":args[0];
        JavaCompiler compiler=ToolProvider.getSystemJavaCompiler();
        DiagnosticCollector<JavaFileObject> diagnostics=new DiagnosticCollector<>();
        try(StandardJavaFileManager standard=compiler.getStandardFileManager(diagnostics,Locale.ROOT,java.nio.charset.Charset.forName(managerEncoding))) {
            CaptureManager manager=new CaptureManager(standard);
            DataInputStream input=new DataInputStream(System.in);
            if(perSource&&input.readInt()!=0x4a325332)throw new IOException("invalid owned source v2 magic");
            int count=input.readInt();if(count<0||count>100000)throw new IOException("invalid source count");
            List<SnapshotSource> files=new ArrayList<>();
            Set<URI> sourceUris=new HashSet<>();
            for(int i=0;i<count;i++) {
                String path=StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(inputBytes(input,1<<20))).toString();
                String encoding=perSource?StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(inputBytes(input,32))).toString():args[0];
                if(perSource&&!encoding.equals("UTF-8")&&!encoding.equals("ISO-8859-1"))throw new IOException("invalid per-source codec");
                SnapshotSource file=new SnapshotSource(path,inputBytes(input,1<<28),encoding);
                if(!sourceUris.add(file.toUri()))throw new IOException("duplicate owned source URI");
                files.add(file);
            }
            if(input.read()!=-1)throw new IOException("unexpected source snapshot suffix");
            List<String> options=List.of("-proc:none","-implicit:none","-encoding",managerEncoding,"--class-path",args[1],"--source-path",args[1],"-Xlint:none");
            record("OPTIONS",String.join("\u0000",options));
            JavacTask task=(JavacTask)compiler.getTask(null,manager,diagnostics,options,null,files);
            List<CompilationUnitTree> units=new ArrayList<>(); for(CompilationUnitTree unit:task.parse())units.add(unit);
            Trees trees=Trees.instance(task);
            DeclaredFieldConstants declaredConstants=new DeclaredFieldConstants();
            declaredConstants.capture(units,trees);
            task.analyze();
            for(CompilationUnitTree unit:units) {
                SnapshotSource snapshot=files.stream().filter(file->file.toUri().equals(unit.getSourceFile().toUri())).findFirst().orElseThrow();
                String decoded=unit.getSourceFile().getCharContent(true).toString();
                record(perSource?"SOURCEv2":"SOURCE",unit.getSourceFile().toUri().toString(),sha(snapshot.originalBytes),sha(decoded.getBytes(StandardCharsets.UTF_16LE)),snapshot.encoding);
                new Scan(trees,task.getElements(),task.getTypes(),unit).scan(unit,null);
            }
            declaredConstants.emit(trees,task.getElements(),task.getTypes());
            // Freeze the old protocol completely before the new generation epoch.
            ResultUses resultUses=resultUse?new ResultUses(task,trees):null;
            if(resultUse){suppressRecords=true;try{for(CompilationUnitTree unit:units)resultUses.capture(unit);}finally{suppressRecords=false;}}
            for(String[] dependency:manager.dependencies.values())record("DEPENDENCY",dependency);
            int errors=0;
            for(Diagnostic<? extends JavaFileObject> diagnostic:diagnostics.getDiagnostics()) {
                if(diagnostic.getKind()==Diagnostic.Kind.ERROR)errors++;
                record("DIAGNOSTIC",diagnostic.getKind().toString(),diagnostic.getCode(),diagnostic.getMessage(Locale.ROOT));
            }
            record("SUMMARY",Integer.toString(units.size()),Integer.toString(manager.dependencies.size()),Integer.toString(errors));
            if(errors!=0)System.exit(2);
            if(!resultUse)return;
            for(String[] argument:constructorArguments)record("CONSTRUCTOR_ARGUMENT_ADAPTATION_V1",argument);
            record("CONSTRUCTOR_ARGUMENT_EPOCH_V1",Integer.toString(constructorArguments.size()),"0","PUBLIC_JAVAC_CHAIN_ARGUMENT_V1");
            List<String[]> typeOperations=new ArrayList<>();
            List<String[]> catchSelections=new ArrayList<>();
            List<String[]> methodTypeParameters=new ArrayList<>();
            suppressRecords=true;
            try{for(CompilationUnitTree unit:units){Scan scan=new Scan(trees,task.getElements(),task.getTypes(),unit);scan.explicitTypeOperations=typeOperations;scan.catchSelections=catchSelections;scan.methodTypeParameters=methodTypeParameters;scan.scan(unit,null);}}
            finally{suppressRecords=false;}
            Iterations iterations=new Iterations(task,trees,resultUses);resultUses.iterations=iterations;
            suppressRecords=true;try{for(CompilationUnitTree unit:units)iterations.capture(unit);}finally{suppressRecords=false;}
            Functionals functionals=new Functionals(task,trees,resultUses);resultUses.functionals=functionals;
            suppressRecords=true;try{for(CompilationUnitTree unit:units)functionals.capture(unit);}finally{suppressRecords=false;}
            task.addTaskListener(functionals);task.addTaskListener(iterations);task.addTaskListener(resultUses);task.generate();
            iterations.completeConsumers();resultUses.emit();iterations.emit();
            for(String[] selectedCatch:catchSelections)record("CATCH_SELECTION_V1",selectedCatch);
            record("CATCH_EPOCH_V1",Integer.toString(catchSelections.size()),"0","PUBLIC_JAVAC_CATCH_EPOCH_V1");
            for(String[] operation:typeOperations)record("EXECUTABLE_TYPE_OPERATION_V1",operation);
            record("TYPE_OPERATION_EPOCH_V1",Integer.toString(typeOperations.size()),"0","PUBLIC_JAVAC_EXPLICIT_TYPE_OPERATION_V1");
            for(String[] parameter:methodTypeParameters)record("METHOD_TYPE_PARAMETER_V1",parameter);
            record("METHOD_TYPE_PARAMETER_EPOCH_V1",Integer.toString(methodTypeParameters.size()),"PUBLIC_JAVAC_METHOD_TYPE_PARAMETER_EPOCH_V1");
            for(String[] dependency:manager.dependencies.values())record("RESULT_USE_DEPENDENCY_V1",dependency);
            int generatedErrors=0;for(Diagnostic<? extends JavaFileObject> d:diagnostics.getDiagnostics())if(d.getKind()==Diagnostic.Kind.ERROR)generatedErrors++;
            for(Map.Entry<String,ByteArrayOutputStream> output:manager.generated.entrySet())record("RESULT_USE_CLASS_OUTPUT_V1",output.getKey(),sha(output.getValue().toByteArray()));
            functionals.emit(manager,generatedErrors);
            record("RESULT_USE_EPOCH_V1",Integer.toString(resultUses.calls.size()),Integer.toString(manager.generated.size()),Integer.toString(generatedErrors));
            if(generatedErrors!=0)System.exit(3);
        }
    }
}
