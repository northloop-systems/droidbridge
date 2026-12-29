import java.util.List;
import java.util.Map;
import jdk.internal.org.objectweb.asm.Opcodes;
import jdk.internal.org.objectweb.asm.Type;
import jdk.internal.org.objectweb.asm.tree.ClassNode;
import jdk.internal.org.objectweb.asm.tree.FieldNode;
import jdk.internal.org.objectweb.asm.tree.MethodNode;

/** The code of methods that do nothing. */
final class Stubs {
    private static final int CONSTANT = Opcodes.ACC_PUBLIC | Opcodes.ACC_STATIC | Opcodes.ACC_FINAL;

    /** Android gives empty ones of these rather than none, and apps rely on that. */
    private static final Map<String, String> EMPTY = Map.of("java/util/List", "java/util/ArrayList", "java/util/Collection", "java/util/ArrayList",
            "java/util/Set", "java/util/HashSet", "java/util/Map", "java/util/HashMap");

    private Stubs() { }

    static MethodNode method(ClassNode owner, boolean inInterface, int access, String name, String type) {
        MethodNode method = new MethodNode(inInterface ? access & ~Opcodes.ACC_PROTECTED | Opcodes.ACC_PUBLIC : access, name, type, null, null);
        say(method, owner, name);
        Type result = Type.getReturnType(type);
        boolean isStatic = (access & Opcodes.ACC_STATIC) != 0;
        // A builder, for example.
        if (!isStatic && result.getSort() == Type.OBJECT && result.getInternalName().equals(owner.name)) method.visitVarInsn(Opcodes.ALOAD, 0);
        else if (EMPTY.containsKey(result.getInternalName())) {
            method.visitTypeInsn(Opcodes.NEW, EMPTY.get(result.getInternalName()));
            method.visitInsn(Opcodes.DUP);
            method.visitMethodInsn(Opcodes.INVOKESPECIAL, EMPTY.get(result.getInternalName()), "<init>", "()V", false);
        } else nothing(method, result);
        method.visitInsn(result.getOpcode(Opcodes.IRETURN));
        return method;
    }

    /** A method of OpenGL or EGL, which C has too. */
    static MethodNode drawing(int access, String name, String type) {
        MethodNode method = new MethodNode(access, name, type, null, null);
        Type[] given = Type.getArgumentTypes(type);
        method.visitLdcInsn(name);
        method.visitLdcInsn(type);
        method.visitIntInsn(Opcodes.BIPUSH, given.length);
        method.visitTypeInsn(Opcodes.ANEWARRAY, "java/lang/Object");
        int at = 0;
        for (int i = 0; i < given.length; i++) {
            method.visitInsn(Opcodes.DUP);
            method.visitIntInsn(Opcodes.BIPUSH, i);
            method.visitVarInsn(given[i].getOpcode(Opcodes.ILOAD), at);
            String box = box(given[i]);
            if (box != null) method.visitMethodInsn(Opcodes.INVOKESTATIC, box, "valueOf", "(" + given[i] + ")L" + box + ";", false);
            method.visitInsn(Opcodes.AASTORE);
            at += given[i].getSize();
        }
        method.visitMethodInsn(Opcodes.INVOKESTATIC, "ddb/runtime/Gl", "call", "(Ljava/lang/String;Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/Object;", false);
        Type result = Type.getReturnType(type);
        String box = box(result);
        if (result.getSort() == Type.VOID) method.visitInsn(Opcodes.POP);
        else method.visitTypeInsn(Opcodes.CHECKCAST, box != null ? box : result.getInternalName());
        if (box != null) method.visitMethodInsn(Opcodes.INVOKEVIRTUAL, box, result.getClassName() + "Value", "()" + result, false);
        method.visitInsn(result.getOpcode(Opcodes.IRETURN));
        return method;
    }
    private static String box(Type type) {
        return switch (type.getSort()) {
            case Type.BOOLEAN -> "java/lang/Boolean";
            case Type.INT -> "java/lang/Integer";
            case Type.LONG -> "java/lang/Long";
            case Type.FLOAT -> "java/lang/Float";
            case Type.SHORT -> "java/lang/Short";
            case Type.BYTE -> "java/lang/Byte";
            default -> null;
        };
    }

    /** {@code above} is the type of the constructor above that it calls. */
    static MethodNode constructor(ClassNode owner, int access, String type, String above, boolean said) {
        MethodNode method = new MethodNode(access, "<init>", type, null, null);
        method.visitVarInsn(Opcodes.ALOAD, 0);
        Type[] given = Type.getArgumentTypes(type);
        int at = 1, number = 0;
        boolean same = true;
        for (Type taken : Type.getArgumentTypes(above)) {
            same &= number < given.length && given[number].equals(taken);
            if (same) {
                method.visitVarInsn(taken.getOpcode(Opcodes.ILOAD), at);
                at += taken.getSize();
            } else nothing(method, taken);
            number++;
        }
        method.visitMethodInsn(Opcodes.INVOKESPECIAL, owner.superName, "<init>", above, false);
        if (said) say(method, owner, "<init>");
        method.visitInsn(Opcodes.RETURN);
        return method;
    }

    private static void say(MethodNode method, ClassNode owner, String name) {
        method.visitLdcInsn(owner.name.replace('/', '.') + (name.equals("<init>") ? "" : "." + name));
        method.visitMethodInsn(Opcodes.INVOKESTATIC, "ddb/runtime/Missing", "used", "(Ljava/lang/String;)V", false);
    }

    private static void nothing(MethodNode method, Type type) {
        switch (type.getSort()) {
            case Type.VOID -> { }
            case Type.LONG -> method.visitInsn(Opcodes.LCONST_0);
            case Type.FLOAT -> method.visitInsn(Opcodes.FCONST_0);
            case Type.DOUBLE -> method.visitInsn(Opcodes.DCONST_0);
            case Type.OBJECT, Type.ARRAY -> method.visitInsn(Opcodes.ACONST_NULL);
            default -> method.visitInsn(Opcodes.ICONST_0);
        }
    }

    /** What the compiler makes of an enum with these constants, whose fields are there already. */
    static void addEnum(ClassNode node, List<String> constants) {
        String self = "L" + node.name + ";", array = "[" + self;
        node.fields.add(new FieldNode(Opcodes.ACC_PRIVATE | Opcodes.ACC_STATIC | Opcodes.ACC_FINAL | Opcodes.ACC_SYNTHETIC, "$VALUES", array, null, null));
        MethodNode constructor = new MethodNode(Opcodes.ACC_PRIVATE, "<init>", "(Ljava/lang/String;I)V", null, null);
        for (int i = 0; i < 3; i++) constructor.visitVarInsn(i == 2 ? Opcodes.ILOAD : Opcodes.ALOAD, i);
        constructor.visitMethodInsn(Opcodes.INVOKESPECIAL, node.superName, "<init>", constructor.desc, false);
        constructor.visitInsn(Opcodes.RETURN);
        node.methods.add(constructor);

        MethodNode start = new MethodNode(Opcodes.ACC_STATIC, "<clinit>", "()V", null, null);
        start.visitIntInsn(Opcodes.SIPUSH, constants.size());
        start.visitTypeInsn(Opcodes.ANEWARRAY, node.name);
        for (int i = 0; i < constants.size(); i++) {
            start.visitInsn(Opcodes.DUP);
            start.visitIntInsn(Opcodes.SIPUSH, i);
            start.visitTypeInsn(Opcodes.NEW, node.name);
            start.visitInsn(Opcodes.DUP);
            start.visitLdcInsn(constants.get(i));
            start.visitIntInsn(Opcodes.SIPUSH, i);
            start.visitMethodInsn(Opcodes.INVOKESPECIAL, node.name, "<init>", constructor.desc, false);
            start.visitInsn(Opcodes.DUP);
            start.visitFieldInsn(Opcodes.PUTSTATIC, node.name, constants.get(i), self);
            start.visitInsn(Opcodes.AASTORE);
        }
        start.visitFieldInsn(Opcodes.PUTSTATIC, node.name, "$VALUES", array);
        start.visitInsn(Opcodes.RETURN);
        node.methods.add(start);

        MethodNode values = new MethodNode(CONSTANT & ~Opcodes.ACC_FINAL, "values", "()" + array, null, null);
        values.visitFieldInsn(Opcodes.GETSTATIC, node.name, "$VALUES", array);
        values.visitMethodInsn(Opcodes.INVOKEVIRTUAL, array, "clone", "()Ljava/lang/Object;", false);
        values.visitTypeInsn(Opcodes.CHECKCAST, array);
        values.visitInsn(Opcodes.ARETURN);
        node.methods.add(values);

        MethodNode valueOf = new MethodNode(CONSTANT & ~Opcodes.ACC_FINAL, "valueOf", "(Ljava/lang/String;)" + self, null, null);
        valueOf.visitLdcInsn(Type.getObjectType(node.name));
        valueOf.visitVarInsn(Opcodes.ALOAD, 0);
        valueOf.visitMethodInsn(Opcodes.INVOKESTATIC, "java/lang/Enum", "valueOf", "(Ljava/lang/Class;Ljava/lang/String;)Ljava/lang/Enum;", false);
        valueOf.visitTypeInsn(Opcodes.CHECKCAST, node.name);
        valueOf.visitInsn(Opcodes.ARETURN);
        node.methods.add(valueOf);
    }
}
