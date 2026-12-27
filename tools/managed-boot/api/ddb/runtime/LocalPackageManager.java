package ddb.runtime;

import android.content.ComponentName;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.ApplicationInfo;
import android.content.pm.ComponentInfo;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.content.pm.ProviderInfo;
import android.content.res.Resources;
import android.os.Bundle;

/** Reads snapshots of a single admitted process; no installed-app inventory or dispatch authority. */
final class LocalPackageManager extends PackageManager {
    private final StartupProfile profile;

    LocalPackageManager(StartupProfile profile) { this.profile = profile; }

    @Override public boolean hasSystemFeature(String name, int version) {
        // The admitted software display is landscape (32x24; fixture interaction
        // can resize to 40x30). It is not a physical Android device or sensor.
        // Only this unversioned display capability is implemented. Manifest
        // requests and host hardware must never become declared capabilities.
        return version <= 0 && FEATURE_SCREEN_LANDSCAPE.equals(name);
    }

    @Override public ApplicationInfo getApplicationInfo(String name, int flags) throws NameNotFoundException {
        requireLocal(name);
        return appInfo(metadata(flags));
    }

    @Override public PackageInfo getPackageInfo(String name, int flags) throws NameNotFoundException {
        boolean meta = metadata(flags);
        requireLocal(name);
        PackageInfo info = new PackageInfo();
        info.packageName = profile.packageName;
        info.versionName = profile.versionName;
        info.setLongVersionCode(profile.longVersionCode);
        info.applicationInfo = appInfo(meta);
        return info;
    }

    @Override public ActivityInfo getActivityInfo(ComponentName name, int flags) throws NameNotFoundException {
        boolean meta = metadata(flags);
        requireComponent(name);
        if (!profile.activityName.equals(name.getClassName())) throw new NameNotFoundException("unregistered local activity");
        ActivityInfo info = new ActivityInfo();
        component(info, profile.activityName, meta);
        info.exported = true;
        info.screenOrientation = profile.requestedOrientation;
        info.metaData = meta && profile.activityMetadata.size() != 0 ? new Bundle(profile.activityMetadata) : null;
        return info;
    }

    @Override public ProviderInfo getProviderInfo(ComponentName name, int flags) throws NameNotFoundException {
        boolean meta = metadata(flags);
        requireComponent(name);
        for (StartupProfile.Provider p : profile.providers)
            if (p.name.equals(name.getClassName())) return providerInfo(p, meta);
        throw new NameNotFoundException("unregistered local provider");
    }

    @Override public ProviderInfo resolveContentProvider(String authority, int flags) {
        boolean meta = metadata(flags);
        if (authority == null || authority.length() > 512) return null;
        for (StartupProfile.Provider p : profile.providers)
            for (String alias : p.authority.split(";"))
                if (alias.equals(authority)) return providerInfo(p, meta);
        return null;
    }

    @Override public Intent getLaunchIntentForPackage(String name) {
        if (!profile.packageName.equals(name)) return null;
        return new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                .setComponent(new ComponentName(profile.packageName, profile.activityName));
    }

    @Override public Resources getResourcesForApplication(String name) throws NameNotFoundException {
        requireLocal(name);
        return profile.packageResources;
    }

    @Override public CharSequence getApplicationLabel(ApplicationInfo info) {
        // Do not treat caller-writable ApplicationInfo as resource authority.
        if (info == null || !profile.packageName.equals(info.packageName))
            throw new IllegalArgumentException("nonlocal application");
        if (profile.unavailableLiteralLabel)
            throw new Resources.NotFoundException("application label syntax outside supported default resources");
        if (profile.literalLabel != null) return profile.literalLabel;
        if (profile.labelRes != 0) return profile.packageResources.getText(profile.labelRes);
        return profile.packageName;
    }

    ProviderInfo providerInfo(StartupProfile.Provider declaration, boolean meta) {
        ProviderInfo info = new ProviderInfo();
        component(info, declaration.name, meta);
        info.authority = declaration.authority;
        info.initOrder = declaration.initOrder;
        info.metaData = meta && declaration.metadata.size() != 0 ? new Bundle(declaration.metadata) : null;
        return info;
    }

    ApplicationInfo appInfo(boolean meta) {
        ApplicationInfo info = new ApplicationInfo();
        info.name = profile.applicationName;
        info.className = profile.applicationName;
        info.packageName = profile.packageName;
        info.processName = profile.packageName;
        info.appComponentFactory = profile.factoryName;
        info.minSdkVersion = profile.minSdk;
        info.targetSdkVersion = profile.targetSdk;
        info.labelRes = profile.labelRes;
        info.nonLocalizedLabel = profile.literalLabel;
        info.metaData = meta && profile.applicationMetadata.size() != 0 ? new Bundle(profile.applicationMetadata) : null;
        return info;
    }

    private void component(ComponentInfo info, String name, boolean meta) {
        info.packageName = profile.packageName;
        info.name = name;
        info.processName = profile.packageName;
        info.applicationInfo = appInfo(meta);
    }

    private void requireLocal(String name) throws NameNotFoundException {
        if (!profile.packageName.equals(name)) throw new NameNotFoundException("nonlocal application");
    }

    private void requireComponent(ComponentName component) throws NameNotFoundException {
        if (component == null) throw new NameNotFoundException("missing component");
        requireLocal(component.getPackageName());
    }

    private static boolean metadata(int flags) {
        if ((flags & ~GET_META_DATA) != 0)
            throw new UnsupportedOperationException("flags outside admitted package metadata");
        return (flags & GET_META_DATA) != 0;
    }
}
