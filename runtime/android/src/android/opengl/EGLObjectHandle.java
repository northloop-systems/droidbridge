package android.opengl;

/** Something of EGL, by its number there. */
public abstract class EGLObjectHandle {
    private final long handle;

    protected EGLObjectHandle(long handle) { this.handle = handle; }

    public long getNativeHandle() { return handle; }
    @Override public boolean equals(Object other) {
        return other != null && other.getClass() == getClass() && ((EGLObjectHandle) other).handle == handle;
    }
    @Override public int hashCode() { return 31 * 17 + Long.hashCode(handle); }

    /** The object for a number. The type is as in a class file. */
    public static EGLObjectHandle ddbOf(String type, long handle) {
        switch (type) {
            case "Landroid/opengl/EGLDisplay;": return new EGLDisplay(handle);
            case "Landroid/opengl/EGLConfig;": return new EGLConfig(handle);
            case "Landroid/opengl/EGLContext;": return new EGLContext(handle);
            case "Landroid/opengl/EGLSurface;": return new EGLSurface(handle);
            case "Landroid/opengl/EGLImage;": return new EGLImage(handle);
            case "Landroid/opengl/EGLSync;": return new EGLSync(handle);
            default: throw new UnsupportedOperationException("EGL has no " + type);
        }
    }
}
