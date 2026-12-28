package android.view;

import android.content.Context;
import android.graphics.Rect;
import java.util.LinkedHashSet;
import java.util.Objects;

public class SurfaceView extends View {
    private final Holder holder = new Holder();

    public SurfaceView(Context owner) { super(owner); }
    public SurfaceHolder getHolder() { return holder; }
    @Override void validateLayout(int w, int h) { holder.validateSize(w, h); }
    @Override void update() { holder.refresh(); }
    @Override void disconnect() { holder.destroy(); }

    private final class Holder implements SurfaceHolder {
        private final LinkedHashSet<Callback> callbacks = new LinkedHashSet<>();
        private Surface surface = new Surface();
        private boolean active, creating;
        private int width, height, fixedWidth, fixedHeight;
        private static final int FORMAT = 1; // RGBA_8888

        public Surface getSurface() { return surface; }
        public Rect getSurfaceFrame() { return new Rect(0, 0, width, height); }
        public boolean isCreating() { return creating; }

        public void addCallback(Callback callback) {
            Window.checkMutation();
            callbacks.add(Objects.requireNonNull(callback));
        }

        public void removeCallback(Callback callback) {
            Window.checkMutation();
            callbacks.remove(callback);
        }

        public void setFormat(int value) {
            Window.checkMutation();
            if (value != 1 && value != -1) throw new UnsupportedOperationException("only opaque RGBA_8888");
        }

        public void setFixedSize(int w, int h) {
            Window.checkMutation();
            checkSize(w, h);
            fixedWidth = w;
            fixedHeight = h;
            refresh();
        }

        public void setSizeFromLayout() {
            Window.checkMutation();
            if (getWidth() != 0 && getHeight() != 0) checkSize(getWidth(), getHeight());
            fixedWidth = fixedHeight = 0;
            refresh();
        }

        private void checkSize(int w, int h) {
            int max = android.content.res.Resources.DDB_MAX_DIMENSION;
            if (w < 1 || h < 1 || w > max || h > max) throw new IllegalArgumentException("surface bounds");
        }

        void validateSize(int w, int h) {
            int candidateWidth = fixedWidth == 0 ? w : fixedWidth;
            int candidateHeight = fixedHeight == 0 ? h : fixedHeight;
            if (candidateWidth != 0 && candidateHeight != 0) checkSize(candidateWidth, candidateHeight);
        }

        void refresh() {
            if (!isAttachedToWindow()) return;
            int w = fixedWidth == 0 ? getWidth() : fixedWidth;
            int h = fixedHeight == 0 ? getHeight() : fixedHeight;
            if (w == 0 || h == 0) {
                destroy();
                return;
            }
            checkSize(w, h);
            if (active && !surface.isValid()) destroy();
            if (active && width == w && height == h) return;
            if (!active) {
                surface = Surface.acquire(w, h);
                creating = true;
                active = true;
            } else {
                surface.resize(w, h);
            }
            width = w;
            height = h;
            Window.dispatching = true;
            try {
                if (creating) for (Callback callback : callbacks) callback.surfaceCreated(this);
                for (Callback callback : callbacks) callback.surfaceChanged(this, FORMAT, w, h);
            } finally {
                creating = false;
                Window.dispatching = false;
            }
        }

        void destroy() {
            if (!active) return;
            Window.dispatching = true;
            try {
                for (Callback callback : callbacks) callback.surfaceDestroyed(this);
            } finally {
                surface.release();
                active = false;
                width = height = 0;
                Window.dispatching = false;
            }
        }
    }
}
