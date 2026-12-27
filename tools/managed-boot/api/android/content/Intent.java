package android.content;

import android.net.Uri;
import android.os.Bundle;
import java.util.LinkedHashSet;
import java.util.Collections;
import java.util.Set;

public class Intent {
    public static final String ACTION_MAIN = "android.intent.action.MAIN";
    public static final int FLAG_ACTIVITY_NEW_TASK = 0x10000000;
    public static final String CATEGORY_LAUNCHER = "android.intent.category.LAUNCHER";
    private String action;
    private Uri data;
    private String type;
    private Bundle extras;
    private ComponentName component;
    private String packageName;
    private int flags;
    private final LinkedHashSet<String> categories = new LinkedHashSet<>();

    public Intent() { }
    public Intent(String action) { this.action = action; }
    public Intent(Context context, Class<?> type) { component = new ComponentName(context, type); }
    public Intent setClass(Context context, Class<?> type) { return setComponent(new ComponentName(context, type)); }
    public Intent(String action, Uri data) { this.action = action; this.data = data; }
    public Intent(Intent source) {
        action = source.action; data = source.data; type = source.type;
        component = source.component; packageName = source.packageName; flags = source.flags; categories.addAll(source.categories);
        extras = source.extras == null ? null : new Bundle(source.extras);
    }

    public Uri getData() { return data; }
    public String getDataString() { return data == null ? null : data.toString(); }
    public String getScheme() { return data == null ? null : data.getScheme(); }
    public String getType() { return type; }
    public Intent setData(Uri value) { data = value; type = null; return this; }
    public Intent setType(String value) { type = value; data = null; return this; }
    public Intent setDataAndType(Uri value, String mimeType) { data = value; type = mimeType; return this; }
    private Bundle writableExtras() { if (extras == null) extras = new Bundle(); return extras; }
    public Bundle getExtras() { return extras == null ? null : new Bundle(extras); }
    public boolean hasExtra(String name) { return extras != null && extras.containsKey(name); }
    public void removeExtra(String name) {
        if (extras != null) { extras.remove(name); if (extras.isEmpty()) extras = null; }
    }
    public Intent putExtras(Bundle value) { writableExtras().putAll(value); return this; }
    public Intent replaceExtras(Bundle value) { extras = value == null ? null : new Bundle(value); return this; }
    public Intent putExtra(String name, String value) { writableExtras().putString(name, value); return this; }
    public String getStringExtra(String name) { return extras == null ? null : extras.getString(name); }
    public Intent putExtra(String name, int value) { writableExtras().putInt(name, value); return this; }
    public int getIntExtra(String name, int fallback) { return extras == null ? fallback : extras.getInt(name, fallback); }
    public Intent putExtra(String name, boolean value) { writableExtras().putBoolean(name, value); return this; }
    public boolean getBooleanExtra(String name, boolean fallback) { return extras == null ? fallback : extras.getBoolean(name, fallback); }
    public Intent putExtra(String name, byte value) { writableExtras().putByte(name, value); return this; }
    public byte getByteExtra(String name, byte fallback) { return extras == null ? fallback : extras.getByte(name, fallback); }
    public Intent putExtra(String name, short value) { writableExtras().putShort(name, value); return this; }
    public short getShortExtra(String name, short fallback) { return extras == null ? fallback : extras.getShort(name, fallback); }
    public Intent putExtra(String name, char value) { writableExtras().putChar(name, value); return this; }
    public char getCharExtra(String name, char fallback) { return extras == null ? fallback : extras.getChar(name, fallback); }
    public Intent putExtra(String name, long value) { writableExtras().putLong(name, value); return this; }
    public long getLongExtra(String name, long fallback) { return extras == null ? fallback : extras.getLong(name, fallback); }
    public Intent putExtra(String name, float value) { writableExtras().putFloat(name, value); return this; }
    public float getFloatExtra(String name, float fallback) { return extras == null ? fallback : extras.getFloat(name, fallback); }
    public Intent putExtra(String name, double value) { writableExtras().putDouble(name, value); return this; }
    public double getDoubleExtra(String name, double fallback) { return extras == null ? fallback : extras.getDouble(name, fallback); }


    public String getAction() { return action; }
    public Intent setAction(String value) { action = value; return this; }
    public Intent addCategory(String value) { if (value == null) throw new NullPointerException(); categories.add(value); return this; }
    public boolean hasCategory(String value) { return categories.contains(value); }
    public Set<String> getCategories() {
        return categories.isEmpty() ? null : Collections.unmodifiableSet(new LinkedHashSet<>(categories));
    }
    public Intent setComponent(ComponentName value) { component = value; return this; }
    public ComponentName getComponent() { return component; }
    public Intent setPackage(String value) { packageName = value; return this; }
    public String getPackage() { return packageName; }
    public int getFlags() { return flags; }
    public Intent setFlags(int value) { flags = value; return this; }
    public Intent addFlags(int value) { flags |= value; return this; }
}
