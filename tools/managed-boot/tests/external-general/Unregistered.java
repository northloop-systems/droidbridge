package dev.ddb.external;

// Deliberate negative: signed DEX declares this method, but the selected
// signed module's actual JNI_OnLoad has no corresponding registration.
public final class Unregistered {
    public static native long read();
}
