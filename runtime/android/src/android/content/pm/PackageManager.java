package android.content.pm;

import android.content.ComponentName;
import android.content.Intent;
import android.content.res.Resources;
import android.content.res.XmlResourceParser;

/** Tells an app about itself. It is the only one that is installed. */
public abstract class PackageManager {
    public static final int GET_META_DATA = 128;
    public static final int GET_PERMISSIONS = 4096;
    public static final int PERMISSION_GRANTED = 0;
    public static final int PERMISSION_DENIED = -1;

    public abstract int checkPermission(String permission, String packageName);

    public boolean hasSystemFeature(String name) { return false; }

    public abstract PackageInfo getPackageInfo(String packageName, int flags) throws NameNotFoundException;
    public abstract ActivityInfo getActivityInfo(ComponentName component, int flags) throws NameNotFoundException;
    public abstract ProviderInfo resolveContentProvider(String authority, int flags);
    public abstract Intent getLaunchIntentForPackage(String packageName);
    public abstract CharSequence getApplicationLabel(ApplicationInfo info);
    public abstract Resources getResourcesForApplication(String packageName) throws NameNotFoundException;

    public Resources getResourcesForApplication(ApplicationInfo info) throws NameNotFoundException {
        return getResourcesForApplication(info.packageName);
    }

    public XmlResourceParser getXml(String packageName, int id, ApplicationInfo info) {
        try {
            return getResourcesForApplication(packageName).getXml(id);
        } catch (NameNotFoundException | Resources.NotFoundException missing) {
            return null;
        }
    }

    public abstract ProviderInfo getProviderInfo(ComponentName component, int flags) throws NameNotFoundException;
    public abstract ActivityInfo getReceiverInfo(ComponentName component, int flags) throws NameNotFoundException;
    public abstract ServiceInfo getServiceInfo(ComponentName component, int flags) throws NameNotFoundException;
    public abstract ApplicationInfo getApplicationInfo(String packageName, int flags) throws NameNotFoundException;

    public PackageInfo getPackageInfo(String packageName, PackageInfoFlags flags) throws NameNotFoundException {
        return getPackageInfo(packageName, (int) flags.getValue());
    }
    public ApplicationInfo getApplicationInfo(String packageName, ApplicationInfoFlags flags) throws NameNotFoundException {
        return getApplicationInfo(packageName, (int) flags.getValue());
    }
    public ActivityInfo getActivityInfo(ComponentName component, ComponentInfoFlags flags) throws NameNotFoundException {
        return getActivityInfo(component, (int) flags.getValue());
    }
    public ProviderInfo getProviderInfo(ComponentName component, ComponentInfoFlags flags) throws NameNotFoundException {
        return getProviderInfo(component, (int) flags.getValue());
    }
    public ProviderInfo resolveContentProvider(String authority, ComponentInfoFlags flags) {
        return resolveContentProvider(authority, (int) flags.getValue());
    }

    public ServiceInfo getServiceInfo(ComponentName component, ComponentInfoFlags flags) throws NameNotFoundException {
        return getServiceInfo(component, (int) flags.getValue());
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

    public static class NameNotFoundException extends android.util.AndroidException {
        private static final long serialVersionUID = 1L;
        public NameNotFoundException() { super(); }
        public NameNotFoundException(String message) { super(message); }
    }
}
