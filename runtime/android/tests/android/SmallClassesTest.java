package android;

import android.app.Service;
import android.content.ActivityNotFoundException;
import android.content.ComponentName;
import android.content.ContentProvider;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.content.ContextWrapper;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.content.pm.ProviderInfo;
import android.database.ContentObserver;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.Paint;
import android.graphics.Rect;
import android.hardware.SensorManager;
import android.media.AudioManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.IBinder;
import android.os.Process;
import android.os.Trace;
import android.provider.Settings;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.telephony.PhoneStateListener;
import android.util.Log;
import ddb.runtime.TestApp;
import ddb.testing.Check;
import java.util.List;
import java.util.Set;

/** The classes that only keep a few values, or always give the same answer. */
final class SmallClassesTest {
    static void bundlesHaveTypes() {
        Bundle bundle = new Bundle();
        bundle.putString("text", "a");
        bundle.putInt("int", 1);
        bundle.putBoolean("flag", true);
        bundle.putFloat("float", 1.5f);
        bundle.putString("null", null);
        Check.equal(List.of("a", 1, true, 1.5f), List.of(bundle.getString("text"), bundle.getInt("int"), bundle.getBoolean("flag"), bundle.getFloat("float")));
        Check.equal(List.of("b", 2, true, 2f), List.of(bundle.getString("int", "b"), bundle.getInt("text", 2), bundle.getBoolean("x", true), bundle.getFloat("x", 2)));
        Check.equal("a", bundle.getString("text", "b"));
        Check.that(bundle.getInt("x") == 0 && !bundle.getBoolean("x") && bundle.getFloat("x") == 0 && bundle.getString("x") == null, "nothing by itself");
        Check.equal(Set.of("text", "int", "flag", "float", "null"), bundle.keySet());
        Check.that(bundle.containsKey("null") && bundle.size() == 5, "null is there too");
        Bundle copy = new Bundle(bundle);
        copy.putInt("int", 9);
        Check.equal(1, bundle.getInt("int"));
        Check.fails(UnsupportedOperationException.class, "", () -> bundle.keySet().clear());
    }

    static void intentsKeepWhatTheyAreGiven() {
        ComponentName name = new ComponentName("a", "a.B");
        Intent intent = new Intent().setAction("act").setComponent(name).setFlags(1).addFlags(4).addCategory("c").putExtra("k", "v");
        Check.equal(List.of("act", name, 5, Set.of("c"), "v"), List.of(intent.getAction(), intent.getComponent(), intent.getFlags(), intent.getCategories(), intent.getStringExtra("k")));
        Check.that(intent.hasCategory("c") && !intent.hasCategory("d") && intent.getData() == null, "nothing else");
        Check.equal(null, new Intent("a").getCategories());
        Check.fails(NullPointerException.class, "category", () -> intent.addCategory(null));
    }

    static void componentNamesAreValues() {
        Context context = TestApp.context();
        ComponentName name = new ComponentName(context, String.class);
        Check.equal(new ComponentName("test.app", "java.lang.String"), name);
        Check.equal(new ComponentName(context, "java.lang.String").hashCode(), name.hashCode());
        Check.that(!name.equals(new ComponentName("other", "java.lang.String")) && !name.equals(new ComponentName("test.app", "b")) && !name.equals("a"), "others are not the same");
        Check.fails(NullPointerException.class, "", () -> new ComponentName("a", (String) null));
    }

    static void wrappersNeedAContext() {
        ContextWrapper wrapper = new ContextWrapper(null);
        Check.fails(IllegalStateException.class, "not attached", wrapper::getPackageName);
        ContextWrapper good = new ContextWrapper(TestApp.context());
        Check.equal("test.app", good.getPackageName());
        Check.that(good.getAssets() == good.getBaseContext().getAssets() && good.getClassLoader() == good.getBaseContext().getClassLoader()
                && good.getPackageManager() == good.getBaseContext().getPackageManager() && good.getApplicationInfo() != null, "all is passed on");
        Check.fails(android.content.res.Resources.NotFoundException.class, "", () -> good.getString(1));
        Check.fails(android.content.res.Resources.NotFoundException.class, "", () -> good.getText(1));
        Check.fails(IllegalStateException.class, "no Application", good::getApplicationContext);
        Check.fails(NullPointerException.class, "", good::getCacheDir);
        Check.fails(NullPointerException.class, "", good::getFilesDir);
        Check.fails(NullPointerException.class, "", () -> good.openFileInput("a"));
        Check.fails(NullPointerException.class, "", () -> good.openFileOutput("a", 0));
        Check.fails(NullPointerException.class, "", () -> good.getSharedPreferences("a", 0));
    }

    private static final class Provider extends ContentProvider {
        @Override public boolean onCreate() { return true; }
        @Override public Cursor query(Uri uri, String[] projection, String selection, String[] selectionArgs, String sortOrder) { return null; }
        @Override public String getType(Uri uri) { return null; }
        @Override public Uri insert(Uri uri, ContentValues values) { return null; }
        @Override public int delete(Uri uri, String selection, String[] selectionArgs) { return 0; }
        @Override public int update(Uri uri, ContentValues values, String selection, String[] selectionArgs) { return 0; }
    }
    private static ProviderInfo info() {
        ProviderInfo info = new ProviderInfo();
        info.packageName = "test.app";
        return info;
    }
    static void providersAreTheAppsOwn() {
        Context context = TestApp.context();
        ProviderInfo disabled = info(), other = info();
        disabled.enabled = false;
        other.packageName = "other";
        for (ProviderInfo wrong : new ProviderInfo[] {null, disabled, other})
            Check.fails(IllegalStateException.class, "not one of this app's own", () -> new Provider().attachInfo(context, wrong));
        Provider provider = new Provider();
        Check.fails(IllegalStateException.class, "not one of this app's own", () -> provider.attachInfo(null, info()));
        provider.attachInfo(context, info());
        Check.that(provider.getContext() == context, "it started");
        Check.fails(IllegalStateException.class, "attached before", () -> provider.attachInfo(context, info()));
    }

    static void versionsHaveTwoParts() {
        PackageInfo info = new PackageInfo();
        for (long version : new long[] {0, 5, 0xffffffffL, 1L << 32, Long.MAX_VALUE}) {
            info.setLongVersionCode(version);
            Check.equal(version, info.getLongVersionCode());
        }
    }

    static void picturesHaveASize() {
        Bitmap bitmap = Bitmap.createBitmap(3, 4, Bitmap.Config.ARGB_8888);
        Check.equal(List.of(3, 4, Bitmap.Config.ARGB_8888), List.of(bitmap.getWidth(), bitmap.getHeight(), bitmap.getConfig()));
        Check.fails(IllegalArgumentException.class, "0x4", () -> Bitmap.createBitmap(0, 4, Bitmap.Config.ARGB_8888));
        Check.fails(IllegalArgumentException.class, "3x-1", () -> Bitmap.createBitmap(3, -1, Bitmap.Config.ARGB_8888));
        Check.fails(NullPointerException.class, "config", () -> Bitmap.createBitmap(3, 4, null));
        Rect rect = new Rect(1, 2, 4, 6);
        Check.that(rect.width() == 3 && rect.height() == 4 && new Rect().width() == 0, "sides");
        Paint paint = new Paint();
        Check.equal(0xff000000, paint.getColor());
        paint.setColor(5);
        Check.equal(5, paint.getColor());
    }

    static void keysKeepWhatTheyAreFor() {
        KeyGenParameterSpec spec = new KeyGenParameterSpec.Builder("name", KeyProperties.PURPOSE_ENCRYPT).setBlockModes("a").setEncryptionPaddings("b")
                .setDigests("c").setKeySize(256).setRandomizedEncryptionRequired(true).setUserAuthenticationRequired(false).build();
        Check.equal(List.of("name", 1), List.of(spec.getKeystoreAlias(), spec.getPurposes()));
    }

    static void whatIsNotThereSaysSo() {
        Throwable error = new Throwable();
        Check.that(!Log.isLoggable("a", 7), "the log takes nothing");
        Check.equal(0, Log.v("a", "b") + Log.v("a", "b", error) + Log.d("a", "b") + Log.d("a", "b", error) + Log.i("a", "b") + Log.i("a", "b", error)
                + Log.w("a", "b") + Log.w("a", "b", error) + Log.e("a", "b") + Log.e("a", "b", error) + Log.wtf("a", "b") + Log.wtf("a", "b", error));
        Trace.beginSection(null);
        Trace.endSection();
        Trace.beginAsyncSection("a", 1);
        Trace.endAsyncSection("a", 1);
        Trace.setCounter("a", 1);
        Check.that(!Trace.isEnabled(), "nothing is traced");
        SensorManager sensors = new SensorManager();
        sensors.unregisterListener(null);
        Check.that(sensors.getDefaultSensor(1) == null && !sensors.registerListener(null, null, 0), "no sensors");
        AudioManager audio = new AudioManager();
        Check.that(audio.getStreamVolume(3) > 0 && audio.getStreamVolume(3) <= audio.getStreamMaxVolume(3), "the sound is on");
        Check.equal(java.util.Arrays.asList("48000", "480", null), java.util.Arrays.asList(audio.getProperty(AudioManager.PROPERTY_OUTPUT_SAMPLE_RATE), audio.getProperty(AudioManager.PROPERTY_OUTPUT_FRAMES_PER_BUFFER), audio.getProperty("other")));
        new PhoneStateListener().onCallStateChanged(0, "");
        ContentObserver observer = new ContentObserver(null) { };
        observer.onChange(true);
        Check.that(!observer.deliverSelfNotifications(), "nothing changes");
        ContentResolver resolver = new ContentResolver();
        resolver.registerContentObserver(Settings.System.CONTENT_URI, true, observer);
        resolver.unregisterContentObserver(observer);
        Check.equal(List.of(0, 7), List.of(Settings.System.getInt(resolver, Settings.System.ACCELEROMETER_ROTATION, 7), Settings.System.getInt(resolver, "other", 7)));
        Check.equal("content://settings/system", Settings.System.getUriFor("a").toString());
        Service service = new Service() {
            @Override public IBinder onBind(Intent intent) { return null; }
        };
        service.onCreate();
        service.onDestroy();
        Check.equal("m", new ActivityNotFoundException("m").getMessage());
        Check.equal(null, new ActivityNotFoundException().getMessage());
    }

    static void thereIsOneProcess() {
        Check.equal(35, Build.VERSION.SDK_INT);
        Check.equal(new String[] {"arm64-v8a"}, Build.SUPPORTED_ABIS);
        // The app must go on until its window is closed.
        Process.killProcess(Process.myPid());
        Check.fails(SecurityException.class, "no other processes", () -> Process.killProcess(2));
    }
}
