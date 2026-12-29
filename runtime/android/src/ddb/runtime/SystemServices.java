package ddb.runtime;

import android.content.Context;
import java.lang.reflect.Constructor;
import java.lang.reflect.Modifier;
import java.util.Arrays;
import java.util.HashMap;
import java.util.Map;

/**
 * Android's services of which DroidBridge only has the class, as the build made it. Such
 * a service does nothing, and the log says what the app wanted from it.
 */
public final class SystemServices {
    private static final Map<String, String> CLASSES = new HashMap<>();
    private final Map<String, Object> started = new HashMap<>();

    static {
        CLASSES.put("accessibility", "android.view.accessibility.AccessibilityManager");
        CLASSES.put("account", "android.accounts.AccountManager");
        CLASSES.put("activity", "android.app.ActivityManager");
        CLASSES.put("alarm", "android.app.AlarmManager");
        CLASSES.put("appops", "android.app.AppOpsManager");
        CLASSES.put("appwidget", "android.appwidget.AppWidgetManager");
        CLASSES.put("batterymanager", "android.os.BatteryManager");
        CLASSES.put("biometric", "android.hardware.biometrics.BiometricManager");
        CLASSES.put("bluetooth", "android.bluetooth.BluetoothManager");
        CLASSES.put("camera", "android.hardware.camera2.CameraManager");
        CLASSES.put("captioning", "android.view.accessibility.CaptioningManager");
        CLASSES.put("connectivity", "android.net.ConnectivityManager");
        CLASSES.put("device_policy", "android.app.admin.DevicePolicyManager");
        CLASSES.put("display", "android.hardware.display.DisplayManager");
        CLASSES.put("download", "android.app.DownloadManager");
        CLASSES.put("dropbox", "android.os.DropBoxManager");
        CLASSES.put("fingerprint", "android.hardware.fingerprint.FingerprintManager");
        CLASSES.put("game", "android.app.GameManager");
        CLASSES.put("input", "android.hardware.input.InputManager");
        CLASSES.put("input_method", "android.view.inputmethod.InputMethodManager");
        CLASSES.put("jobscheduler", "android.app.job.JobScheduler");
        CLASSES.put("keyguard", "android.app.KeyguardManager");
        CLASSES.put("launcherapps", "android.content.pm.LauncherApps");
        CLASSES.put("locale", "android.app.LocaleManager");
        CLASSES.put("location", "android.location.LocationManager");
        CLASSES.put("media_metrics", "android.media.metrics.MediaMetricsManager");
        CLASSES.put("media_projection", "android.media.projection.MediaProjectionManager");
        CLASSES.put("media_router", "android.media.MediaRouter");
        CLASSES.put("media_session", "android.media.session.MediaSessionManager");
        CLASSES.put("midi", "android.media.midi.MidiManager");
        CLASSES.put("netstats", "android.app.usage.NetworkStatsManager");
        CLASSES.put("notification", "android.app.NotificationManager");
        CLASSES.put("power", "android.os.PowerManager");
        CLASSES.put("print", "android.print.PrintManager");
        CLASSES.put("restrictions", "android.content.RestrictionsManager");
        CLASSES.put("role", "android.app.role.RoleManager");
        CLASSES.put("search", "android.app.SearchManager");
        CLASSES.put("sensor", "android.hardware.SensorManager");
        CLASSES.put("servicediscovery", "android.net.nsd.NsdManager");
        CLASSES.put("shortcut", "android.content.pm.ShortcutManager");
        CLASSES.put("storage", "android.os.storage.StorageManager");
        CLASSES.put("storagestats", "android.app.usage.StorageStatsManager");
        CLASSES.put("telecom", "android.telecom.TelecomManager");
        CLASSES.put("telephony_subscription_service", "android.telephony.SubscriptionManager");
        CLASSES.put("textclassification", "android.view.textclassifier.TextClassificationManager");
        CLASSES.put("textservices", "android.view.textservice.TextServicesManager");
        CLASSES.put("uimode", "android.app.UiModeManager");
        CLASSES.put("usagestats", "android.app.usage.UsageStatsManager");
        CLASSES.put("usb", "android.hardware.usb.UsbManager");
        CLASSES.put("user", "android.os.UserManager");
        CLASSES.put("vibrator", "android.os.Vibrator");
        CLASSES.put("vibrator_manager", "android.os.VibratorManager");
        CLASSES.put("wallpaper", "android.app.WallpaperManager");
        CLASSES.put("wifi", "android.net.wifi.WifiManager");
        CLASSES.put("wifip2p", "android.net.wifi.p2p.WifiP2pManager");
    }

    /** What Android calls the service of this class, or null if it has none. */
    public static String name(Class<?> type) {
        for (Map.Entry<String, String> service : CLASSES.entrySet())
            if (service.getValue().equals(type.getName())) return service.getKey();
        return null;
    }

    /** Some want to know for whom they are. */
    private static Object start(Context context, Class<?> type) throws ReflectiveOperationException {
        for (Constructor<?> each : type.getDeclaredConstructors()) {
            if (!Arrays.equals(each.getParameterTypes(), new Class<?>[] {Context.class})) continue;
            each.setAccessible(true);
            return each.newInstance(context);
        }
        Constructor<?> constructor = type.getDeclaredConstructor();
        constructor.setAccessible(true);
        return constructor.newInstance();
    }

    /** Null if Android has no such service, as in Android. */
    public synchronized Object find(Context context, String name) {
        Object found = started.get(name);
        if (found != null || !CLASSES.containsKey(name)) return found;
        try {
            Class<?> type = Class.forName(CLASSES.get(name));
            // For some there are more kinds than one, and none of them is here.
            if (Modifier.isAbstract(type.getModifiers())) {
                Missing.used(type.getName());
                return null;
            }
            found = start(context, type);
        } catch (ClassNotFoundException missing) {
            Missing.used(CLASSES.get(name));
            return null;
        } catch (ReflectiveOperationException broken) {
            throw new IllegalStateException("the service " + name + " cannot start", broken);
        }
        started.put(name, found);
        return found;
    }
}
