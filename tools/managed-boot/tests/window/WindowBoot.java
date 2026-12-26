package ddb.runtime;

import android.app.Activity;
import android.content.res.Configuration;
import android.view.Surface;
import android.view.SurfaceView;
import android.view.Window;
import android.widget.FrameLayout;
import ddb.assets.AssetBackend;
import java.io.FileNotFoundException;
import java.nio.file.Paths;

public final class WindowBoot {
    public static void main(String[] args) throws Exception {
        StartupProfile profile = StartupProfile.read(Paths.get(args[0]), Paths.get(args[1]));
        AssetBackend empty = new AssetBackend() {
            public AssetFile open(String name) throws FileNotFoundException { throw new FileNotFoundException(name); }
            public String[] list(String name) throws FileNotFoundException {
                if (!name.isEmpty()) throw new FileNotFoundException(name);
                return new String[0];
            }
            public void close() { }
        };
        ManagedProcess.run(profile, WindowBoot.class.getClassLoader(), empty, WindowBoot::exercise);
    }

    private static String exercise(Activity activity) {
        Window window = activity.getWindow();
        FrameLayout root = new FrameLayout(activity);
        window.setContentView(root);
        window.ddbResize(24, 32);
        window.ddbShow();
        if (activity.getResources().getConfiguration().orientation != Configuration.ORIENTATION_PORTRAIT)
            throw new AssertionError("portrait");
        SurfaceView first = new SurfaceView(activity);
        root.addView(first);
        Surface old = first.getHolder().getSurface();
        for (int i = 1; i < 16; i++) root.addView(new SurfaceView(activity));
        SurfaceView extra = new SurfaceView(activity);
        try {
            root.addView(extra);
            throw new AssertionError("surface limit");
        } catch (IllegalStateException expected) {
            if (extra.getParent() != null || extra.isAttachedToWindow()) throw new AssertionError("rollback");
        }
        root.removeView(first);
        root.addView(first);
        if (old.isValid() || old.getGenerationId() == first.getHolder().getSurface().getGenerationId())
            throw new AssertionError("generation reuse");

        boolean[] rejected = {false};
        Thread worker = new Thread(() -> {
            try {
                root.removeAllViews();
            } catch (IllegalStateException expected) {
                rejected[0] = true;
            }
        });
        worker.start();
        try {
            worker.join();
        } catch (InterruptedException failure) {
            throw new AssertionError(failure);
        }
        if (!rejected[0] || root.getChildCount() != 16) throw new AssertionError("worker mutation");
        window.setContentView(extra);
        if (first.getHolder().getSurface().isValid() || !extra.getHolder().getSurface().isValid())
            throw new AssertionError("content replacement");
        window.ddbHide();
        window.ddbResize(32, 24);
        return activity.ddbDriveInteraction();
    }
}
