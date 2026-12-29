package android.util;

/** A value of a resource, and what kind it is. */
public class TypedValue {
    public static final int TYPE_NULL = 0;
    public static final int TYPE_REFERENCE = 1;
    public static final int TYPE_ATTRIBUTE = 2;
    public static final int TYPE_STRING = 3;
    public static final int TYPE_FLOAT = 4;
    public static final int TYPE_DIMENSION = 5;
    public static final int TYPE_FRACTION = 6;
    public static final int TYPE_FIRST_INT = 0x10;
    public static final int TYPE_INT_DEC = 0x10;
    public static final int TYPE_INT_HEX = 0x11;
    public static final int TYPE_INT_BOOLEAN = 0x12;
    public static final int TYPE_LAST_INT = 0x1f;
    public static final int COMPLEX_UNIT_PX = 0;
    public static final int COMPLEX_UNIT_DIP = 1;
    public static final int COMPLEX_UNIT_SP = 2;
    public static final int COMPLEX_UNIT_PT = 3;
    public static final int COMPLEX_UNIT_IN = 4;
    public static final int COMPLEX_UNIT_MM = 5;

    public int type;
    public int data;
    public int assetCookie;
    public int resourceId;
    public int density;
    public int changingConfigurations;
    public CharSequence string;

    public final float getFloat() { return Float.intBitsToFloat(data); }
    public void setTo(TypedValue other) {
        type = other.type;
        data = other.data;
        assetCookie = other.assetCookie;
        resourceId = other.resourceId;
        density = other.density;
        string = other.string;
    }

    public final CharSequence coerceToString() {
        if (type == TYPE_STRING) return string;
        if (type == TYPE_FLOAT) return String.valueOf(getFloat());
        if (type == TYPE_INT_BOOLEAN) return data == 0 ? "false" : "true";
        if (type == TYPE_INT_HEX) return "0x" + Integer.toHexString(data);
        return type >= TYPE_FIRST_INT && type <= TYPE_LAST_INT ? String.valueOf(data) : null;
    }
    public float getDimension(DisplayMetrics metrics) { return complexToDimension(data, metrics); }
    /** The upper 24 bits, of which two others say where the point is. */
    public static float complexToFloat(int data) {
        int[] fraction = {8, 15, 23, 31};
        return (data & 0xffffff00) / (float) (1L << fraction[data >> 4 & 3]);
    }
    public static float complexToDimension(int data, DisplayMetrics metrics) { return applyDimension(data & 15, complexToFloat(data), metrics); }

    /** In pixels. */
    public static float applyDimension(int unit, float value, DisplayMetrics metrics) {
        switch (unit) {
            case COMPLEX_UNIT_PX: return value;
            case COMPLEX_UNIT_DIP: return value * metrics.density;
            case COMPLEX_UNIT_SP: return value * metrics.scaledDensity;
            case COMPLEX_UNIT_PT: return value * metrics.xdpi / 72;
            case COMPLEX_UNIT_IN: return value * metrics.xdpi;
            case COMPLEX_UNIT_MM: return value * metrics.xdpi / 25.4f;
            default: return 0;
        }
    }
}
