package android.view;

import android.content.pm.ActivityInfo;

public interface WindowManager {
    Display getDefaultDisplay();

    /** Mutable window attribute values; only the bounded software-window subset can be applied. */
    class LayoutParams extends ViewGroup.LayoutParams {
        public static final int TYPE_APPLICATION = 2;
        public static final int FLAG_DIM_BEHIND = 2, FLAG_NOT_FOCUSABLE = 8, FLAG_NOT_TOUCHABLE = 16,
                FLAG_KEEP_SCREEN_ON = 128, FLAG_LAYOUT_IN_SCREEN = 256, FLAG_FULLSCREEN = 1024, FLAG_SECURE = 8192;
        public static final int LAYOUT_CHANGED = 1, TYPE_CHANGED = 2, FLAGS_CHANGED = 4, FORMAT_CHANGED = 8,
                SCREEN_ORIENTATION_CHANGED = 1024;
        public int x, y, gravity, flags;
        public int type, format;
        public int screenOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED;
        public LayoutParams() { this(TYPE_APPLICATION); }
        public LayoutParams(int type) { this(type, 0); }
        public LayoutParams(int type, int flags) { this(type, flags, -1); }
        public LayoutParams(int type, int flags, int format) { this(MATCH_PARENT, MATCH_PARENT, type, flags, format); }
        public LayoutParams(int width, int height, int type, int flags, int format) {
            this(width, height, 0, 0, type, flags, format);
        }
        public LayoutParams(int width, int height, int x, int y, int type, int flags, int format) {
            super(width, height);
            this.x = x; this.y = y; this.type = type; this.flags = flags; this.format = format;
        }
        public final int copyFrom(LayoutParams source) {
            java.util.Objects.requireNonNull(source);
            int changes = 0;
            if (width != source.width || height != source.height || x != source.x || y != source.y || gravity != source.gravity)
                changes |= LAYOUT_CHANGED;
            if (type != source.type) changes |= TYPE_CHANGED;
            if (flags != source.flags) changes |= FLAGS_CHANGED;
            if (format != source.format) changes |= FORMAT_CHANGED;
            if (screenOrientation != source.screenOrientation) changes |= SCREEN_ORIENTATION_CHANGED;
            width = source.width; height = source.height; x = source.x; y = source.y; gravity = source.gravity;
            type = source.type; flags = source.flags; format = source.format; screenOrientation = source.screenOrientation;
            return changes;
        }
    }
}
