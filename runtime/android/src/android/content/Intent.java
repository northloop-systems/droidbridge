package android.content;

import android.net.Uri;
import android.os.Bundle;
import android.os.Parcelable;
import java.io.Serializable;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashSet;
import java.util.Objects;
import java.util.Set;

/** Says what is wanted from an Activity, a service or a receiver. */
public class Intent implements Cloneable {
    public static final String ACTION_MAIN = "android.intent.action.MAIN";
    public static final String ACTION_VIEW = "android.intent.action.VIEW";
    public static final String CATEGORY_LAUNCHER = "android.intent.category.LAUNCHER";
    public static final int FLAG_ACTIVITY_NEW_TASK = 0x10000000;
    public static final int FLAG_ACTIVITY_SINGLE_TOP = 0x20000000;
    public static final int FLAG_ACTIVITY_CLEAR_TOP = 0x04000000;

    private final Set<String> categories = new LinkedHashSet<>();
    private Bundle extras = new Bundle();
    private String action;
    private ComponentName component;
    private String packageName;
    private Uri data;
    private String type;
    private int flags;

    public Intent() { }
    public Intent(String action) { this.action = action; }
    public Intent(String action, Uri data) {
        this.action = action;
        this.data = data;
    }
    public Intent(Context context, Class<?> type) { component = new ComponentName(context.getPackageName(), type.getName()); }
    public Intent(String action, Uri data, Context context, Class<?> type) {
        this(context, type);
        this.action = action;
        this.data = data;
    }
    public Intent(Intent like) {
        categories.addAll(like.categories);
        extras = new Bundle(like.extras);
        action = like.action;
        component = like.component;
        packageName = like.packageName;
        data = like.data;
        type = like.type;
        flags = like.flags;
    }
    @Override public Object clone() { return new Intent(this); }

    public String getAction() { return action; }
    public Intent setAction(String value) { action = value; return this; }
    public ComponentName getComponent() { return component; }
    public Intent setComponent(ComponentName value) { component = value; return this; }
    public Intent setClassName(String app, String name) { return setComponent(new ComponentName(app, name)); }
    public Intent setClassName(Context context, String name) { return setClassName(context.getPackageName(), name); }
    public Intent setClass(Context context, Class<?> value) { return setClassName(context, value.getName()); }
    public String getPackage() { return packageName; }
    public Intent setPackage(String value) { packageName = value; return this; }

    public Uri getData() { return data; }
    public String getDataString() { return data == null ? null : data.toString(); }
    public String getScheme() { return data == null ? null : data.getScheme(); }
    public String getType() { return type; }
    // As in Android, each of these two takes away the other.
    public Intent setData(Uri value) { return setDataAndType(value, null); }
    public Intent setType(String value) { return setDataAndType(null, value); }
    public Intent setDataAndType(Uri value, String kind) {
        data = value;
        type = kind;
        return this;
    }

    public int getFlags() { return flags; }
    public Intent setFlags(int value) { flags = value; return this; }
    public Intent addFlags(int value) { flags |= value; return this; }
    public void removeFlags(int value) { flags &= ~value; }

    public Intent addCategory(String value) { categories.add(Objects.requireNonNull(value, "category")); return this; }
    public void removeCategory(String value) { categories.remove(value); }
    public boolean hasCategory(String value) { return categories.contains(value); }
    public Set<String> getCategories() {
        return categories.isEmpty() ? null : Collections.unmodifiableSet(new LinkedHashSet<>(categories));
    }

    /** Null if there are none, as in Android. */
    public Bundle getExtras() { return extras.size() == 0 ? null : new Bundle(extras); }
    public Intent putExtras(Bundle value) { extras.putAll(value); return this; }
    public Intent putExtras(Intent from) { return putExtras(from.extras); }
    public Intent replaceExtras(Bundle value) { extras = value == null ? new Bundle() : new Bundle(value); return this; }
    public boolean hasExtra(String key) { return extras.containsKey(key); }
    public void removeExtra(String key) { extras.remove(key); }

    public Intent putExtra(String key, String value) { extras.putString(key, value); return this; }
    public Intent putExtra(String key, CharSequence value) { extras.putCharSequence(key, value); return this; }
    public Intent putExtra(String key, boolean value) { extras.putBoolean(key, value); return this; }
    public Intent putExtra(String key, byte value) { extras.putByte(key, value); return this; }
    public Intent putExtra(String key, short value) { extras.putShort(key, value); return this; }
    public Intent putExtra(String key, int value) { extras.putInt(key, value); return this; }
    public Intent putExtra(String key, long value) { extras.putLong(key, value); return this; }
    public Intent putExtra(String key, float value) { extras.putFloat(key, value); return this; }
    public Intent putExtra(String key, double value) { extras.putDouble(key, value); return this; }
    public Intent putExtra(String key, Bundle value) { extras.putBundle(key, value); return this; }
    public Intent putExtra(String key, Parcelable value) { extras.putParcelable(key, value); return this; }
    public Intent putExtra(String key, Serializable value) { extras.putSerializable(key, value); return this; }
    public Intent putExtra(String key, String[] value) { extras.putStringArray(key, value); return this; }
    public Intent putExtra(String key, byte[] value) { extras.putByteArray(key, value); return this; }
    public Intent putExtra(String key, int[] value) { extras.putIntArray(key, value); return this; }
    public Intent putExtra(String key, long[] value) { extras.putLongArray(key, value); return this; }
    public Intent putStringArrayListExtra(String key, ArrayList<String> value) { extras.putStringArrayList(key, value); return this; }

    public String getStringExtra(String key) { return extras.getString(key); }
    public CharSequence getCharSequenceExtra(String key) { return extras.getCharSequence(key); }
    public boolean getBooleanExtra(String key, boolean fallback) { return extras.getBoolean(key, fallback); }
    public byte getByteExtra(String key, byte fallback) { return extras.getByte(key, fallback); }
    public short getShortExtra(String key, short fallback) { return extras.getShort(key, fallback); }
    public int getIntExtra(String key, int fallback) { return extras.getInt(key, fallback); }
    public long getLongExtra(String key, long fallback) { return extras.getLong(key, fallback); }
    public float getFloatExtra(String key, float fallback) { return extras.getFloat(key, fallback); }
    public double getDoubleExtra(String key, double fallback) { return extras.getDouble(key, fallback); }
    public Bundle getBundleExtra(String key) { return extras.getBundle(key); }
    public <T extends Parcelable> T getParcelableExtra(String key) { return extras.getParcelable(key); }
    public <T> T getParcelableExtra(String key, Class<T> kind) { return extras.getParcelable(key, kind); }
    public Serializable getSerializableExtra(String key) { return extras.getSerializable(key); }
    public String[] getStringArrayExtra(String key) { return extras.getStringArray(key); }
    public byte[] getByteArrayExtra(String key) { return extras.getByteArray(key); }
    public int[] getIntArrayExtra(String key) { return extras.getIntArray(key); }
    public long[] getLongArrayExtra(String key) { return extras.getLongArray(key); }
    public ArrayList<String> getStringArrayListExtra(String key) { return extras.getStringArrayList(key); }

    @Override public String toString() {
        return "Intent { act=" + action + " dat=" + data + " typ=" + type + " pkg=" + packageName + " cmp=" + component + " }";
    }
}
