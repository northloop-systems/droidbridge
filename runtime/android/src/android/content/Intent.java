package android.content;

import android.net.Uri;
import android.os.Bundle;
import java.util.Collections;
import java.util.LinkedHashSet;
import java.util.Objects;
import java.util.Set;

/** Says what an Activity was started for. */
public class Intent {
    public static final String ACTION_MAIN = "android.intent.action.MAIN";
    public static final String CATEGORY_LAUNCHER = "android.intent.category.LAUNCHER";
    public static final int FLAG_ACTIVITY_NEW_TASK = 0x10000000;

    private final Set<String> categories = new LinkedHashSet<>();
    private final Bundle extras = new Bundle();
    private String action;
    private ComponentName component;
    private int flags;

    public Intent() { }
    public Intent(String action) { this.action = action; }

    public String getAction() { return action; }
    public Intent setAction(String value) { action = value; return this; }
    public ComponentName getComponent() { return component; }
    public Intent setComponent(ComponentName value) { component = value; return this; }
    public Uri getData() { return null; }

    public int getFlags() { return flags; }
    public Intent setFlags(int value) { flags = value; return this; }
    public Intent addFlags(int value) { flags |= value; return this; }

    public Intent addCategory(String value) { categories.add(Objects.requireNonNull(value, "category")); return this; }
    public boolean hasCategory(String value) { return categories.contains(value); }
    public Set<String> getCategories() {
        return categories.isEmpty() ? null : Collections.unmodifiableSet(new LinkedHashSet<>(categories));
    }

    public String getStringExtra(String key) { return extras.getString(key); }
    public Intent putExtra(String key, String value) { extras.putString(key, value); return this; }
}
