package android.content;

import java.util.LinkedHashSet;
import java.util.Collections;
import java.util.Set;

public class Intent {
    public static final String ACTION_MAIN = "android.intent.action.MAIN";
    public static final int FLAG_ACTIVITY_NEW_TASK = 0x10000000;
    public static final String CATEGORY_LAUNCHER = "android.intent.category.LAUNCHER";
    private final android.os.Bundle extras = new android.os.Bundle();
    public String getStringExtra(String key) { return extras.getString(key); }
    public Intent putExtra(String key, String value) { extras.putString(key, value); return this; }
    public android.net.Uri getData() { return null; }
    private String action;
    private ComponentName component;
    private int flags;
    private final LinkedHashSet<String> categories = new LinkedHashSet<>();

    public Intent() { }
    public Intent(String action) { this.action = action; }

    public String getAction() { return action; }
    public Intent setAction(String value) { action = value; return this; }
    public Intent addCategory(String value) { if (value == null) throw new NullPointerException(); categories.add(value); return this; }
    public boolean hasCategory(String value) { return categories.contains(value); }
    public Set<String> getCategories() {
        return categories.isEmpty() ? null : Collections.unmodifiableSet(new LinkedHashSet<>(categories));
    }
    public Intent setComponent(ComponentName value) { component = value; return this; }
    public ComponentName getComponent() { return component; }
    public int getFlags() { return flags; }
    public Intent setFlags(int value) { flags = value; return this; }
    public Intent addFlags(int value) { flags |= value; return this; }
}
