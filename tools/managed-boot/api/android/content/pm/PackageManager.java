package android.content.pm;

import android.content.ComponentName;
import android.content.Intent;
import android.content.res.Resources;

public abstract class PackageManager {
    public static final int GET_META_DATA = 128;
    public static final String FEATURE_SCREEN_LANDSCAPE = "android.hardware.screen.landscape";
    public static final String FEATURE_SCREEN_PORTRAIT = "android.hardware.screen.portrait";
    public static final String FEATURE_TOUCHSCREEN = "android.hardware.touchscreen";
    public static final String FEATURE_FAKETOUCH = "android.hardware.faketouch";
    public static final String FEATURE_CAMERA = "android.hardware.camera";
    public static final String FEATURE_MICROPHONE = "android.hardware.microphone";
    public static final String FEATURE_BLUETOOTH = "android.hardware.bluetooth";
    public static final String FEATURE_WIFI = "android.hardware.wifi";

    public boolean hasSystemFeature(String name) { return hasSystemFeature(name, 0); }
    public abstract boolean hasSystemFeature(String name, int version);

    public abstract PackageInfo getPackageInfo(String packageName, int flags) throws NameNotFoundException;
    public abstract ActivityInfo getActivityInfo(ComponentName component, int flags) throws NameNotFoundException;
    public abstract ProviderInfo resolveContentProvider(String authority, int flags);
    public abstract Intent getLaunchIntentForPackage(String packageName);
    public abstract CharSequence getApplicationLabel(ApplicationInfo info);
    public abstract Resources getResourcesForApplication(String packageName) throws NameNotFoundException;

    public Resources getResourcesForApplication(ApplicationInfo info) throws NameNotFoundException {
        return getResourcesForApplication(info.packageName);
    }

    public abstract ProviderInfo getProviderInfo(ComponentName component, int flags) throws NameNotFoundException;
    public abstract ApplicationInfo getApplicationInfo(String packageName, int flags) throws NameNotFoundException;

    public PackageInfo getPackageInfo(String packageName, PackageInfoFlags flags) throws NameNotFoundException {
        return getPackageInfo(packageName, localFlags(flags.getValue()));
    }
    public ApplicationInfo getApplicationInfo(String packageName, ApplicationInfoFlags flags) throws NameNotFoundException {
        return getApplicationInfo(packageName, localFlags(flags.getValue()));
    }
    public ActivityInfo getActivityInfo(ComponentName component, ComponentInfoFlags flags) throws NameNotFoundException {
        return getActivityInfo(component, localFlags(flags.getValue()));
    }
    public ProviderInfo getProviderInfo(ComponentName component, ComponentInfoFlags flags) throws NameNotFoundException {
        return getProviderInfo(component, localFlags(flags.getValue()));
    }
    public ProviderInfo resolveContentProvider(String authority, ComponentInfoFlags flags) {
        return resolveContentProvider(authority, localFlags(flags.getValue()));
    }

    private static int localFlags(long flags) {
        if ((flags & ~((long) GET_META_DATA)) != 0)
            throw new UnsupportedOperationException("flags outside admitted package metadata");
        return (int) flags;
    }

    public static final class PackageInfoFlags {
        private final long value;
        private PackageInfoFlags(long value) { this.value = value; }
        public static PackageInfoFlags of(long value) { return new PackageInfoFlags(value); }
        public long getValue() { return value; }
    }
    public static final class ApplicationInfoFlags {
        private final long value;
        private ApplicationInfoFlags(long value) { this.value = value; }
        public static ApplicationInfoFlags of(long value) { return new ApplicationInfoFlags(value); }
        public long getValue() { return value; }
    }
    public static final class ComponentInfoFlags {
        private final long value;
        private ComponentInfoFlags(long value) { this.value = value; }
        public static ComponentInfoFlags of(long value) { return new ComponentInfoFlags(value); }
        public long getValue() { return value; }
    }

    public static class NameNotFoundException extends Exception {
        private static final long serialVersionUID = 1L;
        public NameNotFoundException() { super(); }
        public NameNotFoundException(String message) { super(message); }
    }
}
