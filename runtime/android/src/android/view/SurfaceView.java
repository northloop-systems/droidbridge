package android.view;

import android.content.Context;
import android.content.res.Resources;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import java.util.LinkedHashSet;
import java.util.Objects;
import java.util.Set;
import java.util.function.Consumer;

/** The view that the app's ARM64 code draws into. */
public class SurfaceView extends View {
    private final Holder holder = new Holder();

    public SurfaceView(Context context) { super(context); }
    public SurfaceHolder getHolder() { return holder; }

    @Override void validateLayout(int width, int height) { holder.validateSize(width, height); }
    @Override void update() { holder.refresh(); }
    @Override void disconnect() { holder.destroy(); }

    private final class Holder implements SurfaceHolder {
        private final Set<Callback> callbacks = new LinkedHashSet<>();
        private Surface surface = new Surface();
        private boolean active;
        private boolean creating;
        private int width;
        private int height;
        /** What the app asked for, or 0 for the size of the view. */
        private int fixedWidth;
        private int fixedHeight;

        @Override public Surface getSurface() { return surface; }
        @Override public Rect getSurfaceFrame() { return new Rect(0, 0, width, height); }
        @Override public boolean isCreating() { return creating; }

        @Override public void addCallback(Callback callback) {
            Window.checkMutation();
            callbacks.add(Objects.requireNonNull(callback, "callback"));
        }
        @Override public void removeCallback(Callback callback) {
            Window.checkMutation();
            callbacks.remove(callback);
        }

        @Override public void setFormat(int format) {
            Window.checkMutation();
            if (format != PixelFormat.RGBA_8888 && format != PixelFormat.OPAQUE)
                throw new UnsupportedOperationException("surface format " + format);
        }
        @Override public void setFixedSize(int newWidth, int newHeight) {
            Window.checkMutation();
            checkSize(newWidth, newHeight);
            fixedWidth = newWidth;
            fixedHeight = newHeight;
            refresh();
        }
        @Override public void setSizeFromLayout() {
            Window.checkMutation();
            if (getWidth() != 0 && getHeight() != 0) checkSize(getWidth(), getHeight());
            fixedWidth = fixedHeight = 0;
            refresh();
        }

        private void checkSize(int newWidth, int newHeight) {
            int most = Resources.DDB_MAX_DIMENSION;
            if (newWidth < 1 || newHeight < 1 || newWidth > most || newHeight > most)
                throw new IllegalArgumentException("surface size " + newWidth + "x" + newHeight);
        }
        void validateSize(int viewWidth, int viewHeight) {
            int newWidth = fixedWidth == 0 ? viewWidth : fixedWidth;
            int newHeight = fixedHeight == 0 ? viewHeight : fixedHeight;
            if (newWidth != 0 && newHeight != 0) checkSize(newWidth, newHeight);
        }

        /** Makes the surface what the view and the app want it to be now. */
        void refresh() {
            if (!isAttachedToWindow()) return;
            int newWidth = fixedWidth == 0 ? getWidth() : fixedWidth;
            int newHeight = fixedHeight == 0 ? getHeight() : fixedHeight;
            if (newWidth == 0 || newHeight == 0) {
                destroy();
                return;
            }
            checkSize(newWidth, newHeight);
            if (active && !surface.isValid()) destroy();
            if (active && width == newWidth && height == newHeight) return;
            boolean created = !active;
            if (created) surface = Surface.acquire(newWidth, newHeight);
            else surface.resize(newWidth, newHeight);
            active = true;
            width = newWidth;
            height = newHeight;
            creating = created;
            try {
                if (created) tell(callback -> callback.surfaceCreated(this));
                tell(callback -> callback.surfaceChanged(this, PixelFormat.RGBA_8888, newWidth, newHeight));
            } finally {
                creating = false;
            }
        }

        void destroy() {
            if (!active) return;
            try {
                tell(callback -> callback.surfaceDestroyed(this));
            } finally {
                surface.release();
                active = false;
                width = height = 0;
            }
        }

        private void tell(Consumer<Callback> event) {
            Window.dispatching = true;
            try {
                for (Callback callback : callbacks) event.accept(callback);
            } finally {
                Window.dispatching = false;
            }
        }
    }
}
