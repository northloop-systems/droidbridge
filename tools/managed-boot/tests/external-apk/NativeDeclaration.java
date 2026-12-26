package org.northloop.external;
// Deliberately unimplemented: the managed launcher must refuse the descriptor before execution.
public final class NativeDeclaration {
    public static native int requiresNative(String value);
}
