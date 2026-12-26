package android.content;

import java.util.Objects;

public final class ComponentName {
    private final String packageName;
    private final String className;

    public ComponentName(String packageName, String className) {
        this.packageName = Objects.requireNonNull(packageName);
        this.className = Objects.requireNonNull(className);
    }

    public ComponentName(Context context, Class<?> type) {
        this(context.getPackageName(), type.getName());
    }

    public ComponentName(Context context, String className) {
        this(context.getPackageName(), className);
    }

    public String getPackageName() { return packageName; }
    public String getClassName() { return className; }

    @Override public boolean equals(Object value) {
        if (!(value instanceof ComponentName)) return false;
        ComponentName other = (ComponentName) value;
        return packageName.equals(other.packageName) && className.equals(other.className);
    }

    @Override public int hashCode() { return 31 * packageName.hashCode() + className.hashCode(); }
}
