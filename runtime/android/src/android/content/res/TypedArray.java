package android.content.res;

import android.util.TypedValue;

/** The attributes of a view that its XML sets. What only a style or theme says is unset. */
public class TypedArray implements AutoCloseable {
    private final Resources resources;
    /** Null for each that is unset. */
    private final TypedValue[] values;

    TypedArray(Resources resources, TypedValue[] values) {
        this.resources = resources;
        this.values = values;
    }

    /** Its value if it is one of these types, which follow each other. */
    private TypedValue get(int index, int first, int last) {
        TypedValue value = values[index];
        return value != null && value.type >= first && value.type <= last ? value : null;
    }
    private static UnsupportedOperationException wrong(TypedValue value) { return new UnsupportedOperationException("Can't convert value of type " + value.type); }

    public Resources getResources() { return resources; }
    public int length() { return values.length; }
    public int getIndexCount() {
        int count = 0;
        for (TypedValue each : values) if (each != null) count++;
        return count;
    }
    public int getIndex(int at) {
        int left = at;
        for (int i = 0; i < values.length; i++) if (values[i] != null && left-- == 0) return i;
        throw new ArrayIndexOutOfBoundsException(at);
    }
    public boolean hasValue(int index) { return values[index] != null; }
    public boolean hasValueOrEmpty(int index) { return hasValue(index); }
    public boolean getValue(int index, TypedValue out) {
        if (values[index] == null) return false;
        out.setTo(values[index]);
        return true;
    }
    public TypedValue peekValue(int index) { return values[index]; }
    public int getType(int index) { return values[index] == null ? TypedValue.TYPE_NULL : values[index].type; }

    public CharSequence getText(int index) { return values[index] == null ? null : values[index].coerceToString(); }
    public CharSequence[] getTextArray(int index) { return null; }
    public String getString(int index) { return getText(index) == null ? null : getText(index).toString(); }
    public String getNonResourceString(int index) {
        TypedValue value = get(index, TypedValue.TYPE_STRING, TypedValue.TYPE_STRING);
        return value == null || value.resourceId != 0 ? null : value.string.toString();
    }
    public boolean getBoolean(int index, boolean fallback) { return getInt(index, fallback ? 1 : 0) != 0; }
    public int getInt(int index, int fallback) {
        TypedValue value = get(index, TypedValue.TYPE_FIRST_INT, TypedValue.TYPE_LAST_INT);
        return value == null ? fallback : value.data;
    }
    public int getInteger(int index, int fallback) {
        TypedValue value = values[index];
        if (value != null && value.type != TypedValue.TYPE_REFERENCE && get(index, TypedValue.TYPE_FIRST_INT, TypedValue.TYPE_LAST_INT) == null) throw wrong(value);
        return getInt(index, fallback);
    }
    public float getFloat(int index, float fallback) {
        TypedValue value = get(index, TypedValue.TYPE_FLOAT, TypedValue.TYPE_FLOAT);
        return value != null ? value.getFloat() : getInt(index, 0) == 0 && get(index, TypedValue.TYPE_FIRST_INT, TypedValue.TYPE_LAST_INT) == null ? fallback : getInt(index, 0);
    }
    public int getColor(int index, int fallback) { return getInt(index, fallback); }
    public float getDimension(int index, float fallback) {
        TypedValue value = get(index, TypedValue.TYPE_DIMENSION, TypedValue.TYPE_DIMENSION);
        return value == null ? fallback : value.getDimension(resources.getDisplayMetrics());
    }
    public int getDimensionPixelOffset(int index, int fallback) { return (int) getDimension(index, fallback); }
    /** Rounded, but something never becomes nothing. */
    public int getDimensionPixelSize(int index, int fallback) {
        float size = getDimension(index, fallback);
        int rounded = Math.round(size);
        return rounded != 0 || size == 0 ? rounded : size > 0 ? 1 : -1;
    }
    public int getLayoutDimension(int index, int fallback) { return getInt(index, getDimensionPixelSize(index, fallback)); }
    public int getLayoutDimension(int index, String name) {
        TypedValue value = values[index];
        if (value == null) throw new UnsupportedOperationException(getPositionDescription() + ": You must supply a " + name + " attribute.");
        return getLayoutDimension(index, 0);
    }
    public float getFraction(int index, int base, int parent, float fallback) {
        TypedValue value = get(index, TypedValue.TYPE_FRACTION, TypedValue.TYPE_FRACTION);
        return value == null ? fallback : TypedValue.complexToFloat(value.data) * ((value.data & 15) == 0 ? base : parent);
    }
    public int getResourceId(int index, int fallback) { return values[index] == null || values[index].resourceId == 0 ? fallback : values[index].resourceId; }
    public String getPositionDescription() { return "XML"; }

    public void recycle() { }
    @Override public void close() { recycle(); }
}
