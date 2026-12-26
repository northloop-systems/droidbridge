package ddb.runtime;

import android.app.Activity;
import android.app.Application;
import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.content.res.AssetManager;
import android.database.Cursor;
import android.graphics.Canvas;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.view.View;
import ddb.assets.AssetBackend;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.InputStream;
import java.util.Arrays;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;

/** Authored JVM regression; the separately signed fixture exercises the same managed entry. */
public final class ManagedProcessTest {
    private static final String PKG = "ddb.runtime";
    private static final String BASE = PKG + ".ManagedProcessTest$";
    private static final String A = "A: http://schemas.android.com/apk/res/android:";
    private static final String KEY = "fixture/palette.rgb";
    private static final StringBuilder EVENTS = new StringBuilder();
    private static Handler handler;
    private static AssetManager retainedAssets;
    private static InputStream retainedStream;
    private static boolean providerReject;
    private static boolean callbackReject;

    public static void main(String[] args) throws Exception {
        if (args.length != 1) throw new IllegalArgumentException("one test mode");
        String mode = args[0];
        providerReject = "provider".equals(mode);
        callbackReject = "callback".equals(mode);
        String expected = "missing".equals(mode) ? "FileNotFoundException"
                : providerReject ? "required local provider did not initialize"
                : callbackReject ? "posted main callback failed"
                : "result-close".equals(mode) ? "asset manager teardown failed" : null;
        Backend backend = new Backend("missing".equals(mode), "result-close".equals(mode));
        try {
            StartupProfile profile = StartupProfile.parse(manifest(), "Binary APK\nPackage name=" + PKG + " id=7f\n");
            String frame = ManagedProcess.run(profile, ManagedProcessTest.class.getClassLoader(), backend, Activity::ddbBootOnce);
            require(expected == null && "DDB_FRAME 1 32 24\nCLEAR 112233\nEND\n".equals(frame), "wrong frame");
            require("PAQBCSRDXZ".equals(EVENTS.toString()), "startup/lifecycle order changed: " + EVENTS);
        } catch (RuntimeException failure) {
            require(expected != null && (String.valueOf(failure.getMessage()).contains(expected)
                    || failure.getCause() != null && failure.getCause().getClass().getSimpleName().equals(expected)),
                    "wrong startup failure: " + failure);
            if (providerReject || "missing".equals(mode)) require("P".equals(EVENTS.toString()), "startup escaped provider gate");
            if (callbackReject) require("PAQ".equals(EVENTS.toString()), "startup escaped posted callback failure");
            if ("result-close".equals(mode)) require("PAQBCSRDXZ".equals(EVENTS.toString()), "unexpected teardown order");
        }
        require(!ManagedProcess.ddbIsCurrentAssetManager(retainedAssets)
                && !ManagedProcess.ddbIsCurrentAssetManager(null), "managed asset native authority survived teardown");
        if (retainedAssets != null) require(!retainedAssets.ddbIsOpen(), "managed asset open state survived teardown");
        require(backend.closes == 1, "asset backend not closed exactly once");
        require(backend.closes == 1 && backend.opens == backend.fileCloses, "asset handles leaked during teardown");
        if (handler != null) require(!handler.post(() -> { throw new AssertionError("dead main queue ran work"); }), "main queue survived");
        if (retainedAssets != null) expectIo(() -> retainedAssets.open(KEY));
        if (retainedStream != null) expectIo(() -> retainedStream.read());
        System.out.println("Managed Process (" + mode + "): " + EVENTS + ", asset/backend teardown verified");
    }

    public static final class App extends Application {
        @Override public void onCreate() {
            mark('A');
            require(getAssets() == retainedAssets, "Application sees a different asset manager");
            require(ManagedProcess.ddbIsCurrentAssetManager(getAssets()), "real Application assets not admitted");
            try (AssetManager fake = new AssetManager(new Backend(false, false))) {
                require(fake.ddbIsOpen() && !ManagedProcess.ddbIsCurrentAssetManager(fake),
                        "caller-created same-class AssetManager accepted");
            }
            handler = new Handler(Looper.getMainLooper());
            require(handler.post(() -> {
                mark('Q');
                if (callbackReject) throw new IllegalStateException("posted main callback failed");
            }), "main queue unavailable");

            HandlerThread worker = new HandlerThread("ddb-managed-worker");
            worker.setDaemon(true);
            CountDownLatch done = new CountDownLatch(1);
            AtomicReference<Throwable> error = new AtomicReference<>();
            worker.start();
            try {
                Looper loop = worker.getLooper();
                require(loop != null && loop != Looper.getMainLooper(), "worker has no separate Looper");
                require(new Handler(loop).post(() -> {
                    try {
                        require(Thread.currentThread() == worker && Looper.myLooper() == loop, "wrong worker owner");
                        require(!ManagedProcess.ddbIsCurrentAssetManager(getAssets()),
                                "managed native asset identity escaped owner thread");
                        verifyAsset(getAssets());
                    } catch (RuntimeException | Error problem) {
                        error.set(problem);
                    } finally {
                        done.countDown();
                    }
                }), "worker refused callback");
                require(done.await(1, TimeUnit.SECONDS), "worker callback did not run");
                require(error.get() == null, "worker callback failed: " + error.get());
            } catch (InterruptedException interrupted) {
                Thread.currentThread().interrupt();
                throw new AssertionError(interrupted);
            } finally {
                worker.quitSafely();
                try { worker.join(1000); }
                catch (InterruptedException interrupted) { Thread.currentThread().interrupt(); throw new AssertionError(interrupted); }
                require(!worker.isAlive(), "worker queue did not terminate");
            }
        }
    }

    public static final class Provider extends ContentProvider {
        @Override public boolean onCreate() {
            mark('P');
            Context context = getContext();
            require(context.getApplicationContext() instanceof App, "unattached provider");
            retainedAssets = context.getAssets();
            require(ManagedProcess.ddbIsCurrentAssetManager(retainedAssets), "provider native asset identity");
            verifyAsset(retainedAssets);
            return !providerReject;
        }
        @Override public Cursor query(Uri uri, String[] projection, String selection, String[] args, String order) { throw new UnsupportedOperationException(); }
        @Override public String getType(Uri uri) { throw new UnsupportedOperationException(); }
        @Override public Uri insert(Uri uri, ContentValues values) { throw new UnsupportedOperationException(); }
        @Override public int delete(Uri uri, String selection, String[] args) { throw new UnsupportedOperationException(); }
        @Override public int update(Uri uri, ContentValues values, String selection, String[] args) { throw new UnsupportedOperationException(); }
    }

    public static final class AppActivity extends Activity {
        @Override protected void onCreate(Bundle state) {
            mark('B');
            require(state == null && getAssets() == retainedAssets, "cold Activity/app asset mismatch");
            require(ManagedProcess.ddbIsCurrentAssetManager(getAssets()), "real Activity assets not admitted");
            require("PAQB".equals(EVENTS.toString()), "Application callback did not precede Activity");
            try { retainedStream = getAssets().open(KEY); }
            catch (IOException problem) { throw new AssertionError(problem); }
            setContentView(new View(this) {
                @Override protected void onDraw(Canvas canvas) {
                    mark('R');
                    canvas.drawColor(0xff112233);
                }
            });
        }
        @Override protected void onStart() { mark('C'); }
        @Override protected void onResume() { mark('S'); }
        @Override protected void onPause() { mark('D'); }
        @Override protected void onStop() { mark('X'); }
        @Override protected void onDestroy() {
            require(Thread.currentThread() == Looper.getMainLooper().getThread(), "destroy off main");
            require(ManagedProcess.ddbIsCurrentAssetManager(getAssets()), "asset/native identity ended before Activity teardown");
            require(handler.post(() -> {
                require(ManagedProcess.ddbIsCurrentAssetManager(getAssets()), "main terminal transaction lost asset identity");
                mark('Z');
            }), "terminal callback refused");
        }
    }

    private static void verifyAsset(AssetManager assets) {
        try (InputStream stream = assets.open(KEY)) {
            require(Arrays.equals(assets.list("fixture"), new String[] { "palette.rgb" }), "asset directory");
            require(stream.read() == 49 && stream.skip(4) == 4 && stream.read() == 54 && stream.read() == -1,
                    "asset data did not come from backend");
        } catch (IOException error) {
            throw new IllegalStateException("managed asset inaccessible", error);
        }
    }

    private static void mark(char event) {
        require(Looper.myLooper() != null && Looper.myLooper() == Looper.getMainLooper(), "lifecycle callback off main");
        EVENTS.append(event);
    }

    private static final class Backend implements AssetBackend {
        private final boolean missing, badClose;
        private static final byte[] BYTES = { 49, 50, 51, 52, 53, 54 };
        int opens, closes, fileCloses;

        Backend(boolean missing, boolean badClose) { this.missing = missing; this.badClose = badClose; }

        @Override public AssetFile open(String path) throws IOException {
            require(closes == 0, "open after backend teardown");
            if (missing || !KEY.equals(path)) throw new FileNotFoundException(path);
            opens++;
            return new AssetFile() {
                private boolean closed;
                @Override public long length() { return BYTES.length; }
                @Override public int readAt(long offset, byte[] dest, int off, int len) {
                    if (offset >= BYTES.length) return -1;
                    int count = Math.min(len, BYTES.length - (int) offset);
                    System.arraycopy(BYTES, (int) offset, dest, off, count);
                    return count;
                }
                @Override public void close() {
                    require(!closed, "double handle close");
                    closed = true;
                    fileCloses++;
                }
            };
        }

        @Override public String[] list(String path) { return new String[] { "palette.rgb" }; }
        @Override public void close() throws IOException {
            closes++;
            if (badClose) throw new IOException("test backend close refusal");
        }
    }

    @FunctionalInterface
    private interface IoCall { Object run() throws IOException; }

    private static void expectIo(IoCall test) throws IOException {
        try { test.run(); }
        catch (IOException expected) { return; }
        throw new AssertionError("closed asset manager/stream accepted an operation");
    }

    private static String manifest() {
        return String.join("\n",
                "N: android=http://schemas.android.com/apk/res/android (line=1)",
                "  E: manifest (line=1)",
                "    A: package=\"" + PKG + "\"",
                "      E: uses-sdk (line=2)",
                "        " + A + "minSdkVersion=28",
                "        " + A + "targetSdkVersion=35",
                "      E: application (line=3)",
                "        " + A + "name=\"" + BASE + "App\"",
                "          E: provider (line=4)",
                "            " + A + "name=\"" + BASE + "Provider\"",
                "            " + A + "authorities=\"" + PKG + ".provider\"",
                "            " + A + "exported=false",
                "          E: activity (line=5)",
                "            " + A + "name=\"" + BASE + "AppActivity\"",
                "            " + A + "exported=true",
                "              E: intent-filter (line=6)",
                "                  E: action (line=7)",
                "                    " + A + "name=\"android.intent.action.MAIN\"",
                "                  E: category (line=8)",
                "                    " + A + "name=\"android.intent.category.LAUNCHER\"");
    }

    private static void require(boolean okay, String detail) { if (!okay) throw new AssertionError(detail); }
    private ManagedProcessTest() { }
}
