import java.lang.invoke.*;
import java.lang.reflect.*;
import java.net.*;
import java.nio.file.*;

/** JDK caller-scope feasibility contract, not translated production code. */
public class CallerScopeProbe {
    private static void require(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
    private static String error(Method method, Object receiver, Object... arguments) throws Throwable {
        try { method.invoke(receiver, arguments); }
        catch (InvocationTargetException e) {
            require(e.getCause() instanceof IllegalAccessException, "wrong access failure: " + e.getCause());
            return e.getCause().getMessage();
        }
        throw new AssertionError("access unexpectedly allowed");
    }
    public static String run(String path) throws Throwable {
        try (URLClassLoader loader = new URLClassLoader(new URL[]{Path.of(path).toUri().toURL()}, ClassLoader.getPlatformClassLoader())) {
            Class<?> caller = Class.forName("world.Caller", true, loader);
            Class<?> host = Class.forName("world.LookupHost", true, loader);
            Constructor<?> constructor = (Constructor<?>) caller.getMethod("target").invoke(null);
            Object original = caller.getMethod("originalConstructor").invoke(null);
            require(original.getClass() == constructor.getDeclaringClass(), "original nest access");
            error(host.getMethod("direct", Constructor.class), null, constructor);
            MethodHandles.Lookup copied = (MethodHandles.Lookup) host.getMethod("forCaller", Class.class).invoke(null, caller);
            MethodHandles.Lookup cross = MethodHandles.privateLookupIn(caller, MethodHandles.lookup());
            require(copied.lookupClass() == caller && copied.hasFullPrivilegeAccess(), "same-module full privilege");
            require(!cross.hasFullPrivilegeAccess(), "cross-module lookup unexpectedly full");
            MethodType constructorType = MethodType.methodType(Object.class, Object[].class);
            for (MethodHandles.Lookup refused : new MethodHandles.Lookup[]{copied, cross}) {
                try { refused.findVirtual(Constructor.class, "newInstance", constructorType); }
                catch (IllegalAccessException expected) { continue; }
                throw new AssertionError("a transplanted lookup acquired caller-sensitive access");
            }
            MethodHandles.Lookup source = (MethodHandles.Lookup) caller.getMethod("origin").invoke(null);
            require(source.lookupClass() == caller && source.hasFullPrivilegeAccess(), "original source lookup");
            MethodHandle create = source.findVirtual(Constructor.class, "newInstance", constructorType).asFixedArity();
            Object bound = (Object) create.invokeExact((Constructor) constructor, new Object[0]);
            require(bound.getClass() == original.getClass(), "bound caller lost nest access");
            MethodHandle names = source.findStatic(Class.class, "forName", MethodType.methodType(Class.class, String.class));
            require(caller.getField("initializations").getInt(null) == 0, "lookup initialized target");
            Class<?> found = (Class<?>) names.invokeExact("world.OnlyChild");
            require(found.getClassLoader() == loader && caller.getField("initializations").getInt(null) == 1, "caller loader/init");
            require(found == caller.getMethod("originalName", String.class).invoke(null, "world.OnlyChild"), "original loader differs");
            require(caller.getField("initializations").getInt(null) == 1, "target initialized twice");
            try { Class<?> ignored = (Class<?>) names.invokeExact("world.NotThere"); throw new AssertionError("missing class allowed"); }
            catch (ClassNotFoundException expected) { require("world.NotThere".equals(expected.getMessage()), "missing-class message"); }
            Class<?> face = Class.forName("world.NameFunction", false, loader);
            CallSite site = LambdaMetafactory.metafactory(source, "apply", MethodType.methodType(face), MethodType.methodType(Object.class, String.class), names, MethodType.methodType(Class.class, String.class));
            Object function = site.getTarget().invoke();
            require(face.getMethod("apply", String.class).invoke(function, "world.OnlyChild") == found, "metafactory caller loader");
            Class<?> scopeFace = Class.forName("world.ScopeFace", false, loader);
            MethodHandles.Lookup faceLookup = (MethodHandles.Lookup) scopeFace.getMethod("origin").invoke(null);
            require(faceLookup.lookupClass() == scopeFace && faceLookup.hasFullPrivilegeAccess(), "interface source lookup");
            MethodHandle faceNames = faceLookup.findStatic(Class.class, "forName", MethodType.methodType(Class.class, String.class));
            CallSite faceSite = LambdaMetafactory.metafactory(faceLookup, "apply", MethodType.methodType(face), MethodType.methodType(Object.class, String.class), faceNames, MethodType.methodType(Class.class, String.class));
            Object faceFunction = faceSite.getTarget().invoke();
            require(face.getMethod("apply", String.class).invoke(faceFunction, "world.OnlyChild") == found, "interface metafactory caller loader");
            Class<?> ctorFace = Class.forName("world.CtorFunction", false, loader);
            MethodType applyType = MethodType.methodType(Object.class, Constructor.class, Object[].class);
            CallSite ctorSite = LambdaMetafactory.metafactory(source, "apply", MethodType.methodType(ctorFace), applyType, create, applyType);
            Object adapter = ctorSite.getTarget().invoke();
            Method apply = ctorFace.getMethod("apply", Constructor.class, Object[].class);
            require(apply.invoke(adapter, constructor, new Object[0]).getClass() == original.getClass(), "metafactory nest access");
            Class<?> foreign = Class.forName("world.Foreign", true, loader);
            Constructor<?> forbidden = (Constructor<?>) foreign.getMethod("target").invoke(null);
            String directError = error(caller.getMethod("originalForeign", Constructor.class), null, forbidden);
            require(directError.contains("class world.Caller cannot access") && directError.contains("world.Foreign"), "direct access actor");
            Object reference = caller.getMethod("originalReference").invoke(null);
            String referenceError = error(apply, reference, forbidden, new Object[0]);
            String adapterError = error(apply, adapter, forbidden, new Object[0]);
            // Hidden-lambda ordinals/addresses are JVM implementation details.
            // The lexical source owner and denial must still agree.
            for (String message : new String[]{referenceError, adapterError}) {
                require(message.contains("class world.Caller$$Lambda$") && message.contains("world.Foreign") && message.contains("private"), "method-reference access actor");
            }
            Object forwarded = caller.getMethod("forwardedReference").invoke(null);
            require(error(apply, forwarded, forbidden, new Object[0]).equals(directError), "lexical forwarding actor differs");
            return "caller-scope-contract-pass";
        }
    }
}
