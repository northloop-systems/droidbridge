package android.graphics;

import android.content.res.Resources;
import android.util.Log;
import android.util.TypedValue;
import ddb.runtime.PngPicture;
import java.io.ByteArrayOutputStream;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.Arrays;

/** Reads pictures. Only PNG so far; for others it says that it cannot, as Android does for a broken picture. */
public class BitmapFactory {
    public static class Options {
        public Bitmap inBitmap;
        public boolean inMutable;
        public boolean inJustDecodeBounds;
        public int inSampleSize;
        public Bitmap.Config inPreferredConfig = Bitmap.Config.ARGB_8888;
        public boolean inPremultiplied = true;
        public boolean inDither;
        public boolean inPurgeable;
        public boolean inInputShareable;
        public int inDensity;
        public int inTargetDensity;
        public int inScreenDensity;
        public boolean inScaled = true;
        public int outWidth;
        public int outHeight;
        public String outMimeType;
        public Bitmap.Config outConfig;
    }

    public static Bitmap decodeByteArray(byte[] data, int offset, int length) { return decodeByteArray(data, offset, length, null); }
    public static Bitmap decodeByteArray(byte[] data, int offset, int length, Options options) {
        Options wanted = options == null ? new Options() : options;
        wanted.outWidth = wanted.outHeight = -1;
        try {
            PngPicture picture = new PngPicture(Arrays.copyOfRange(data, offset, offset + length));
            int step = Math.max(1, wanted.inSampleSize);
            wanted.outWidth = Math.max(1, picture.width / step);
            wanted.outHeight = Math.max(1, picture.height / step);
            wanted.outMimeType = "image/png";
            wanted.outConfig = Bitmap.Config.ARGB_8888;
            if (wanted.inJustDecodeBounds) return null;
            Bitmap whole = Bitmap.of(picture.width, picture.height, picture.pixels(), picture.hasAlpha());
            if (step > 1) whole = Bitmap.createScaledBitmap(whole, wanted.outWidth, wanted.outHeight, true);
            Bitmap.Config kind = wanted.inPreferredConfig == null ? Bitmap.Config.ARGB_8888 : wanted.inPreferredConfig;
            return wanted.inMutable || kind != whole.getConfig() ? whole.copy(kind, wanted.inMutable) : whole;
        } catch (IOException unreadable) {
            Log.w("DroidBridge", "cannot read a picture: " + unreadable.getMessage());
            return null;
        }
    }

    public static Bitmap decodeStream(InputStream in) { return decodeStream(in, null, null); }
    public static Bitmap decodeStream(InputStream in, Rect padding, Options options) {
        if (in == null) return null;
        ByteArrayOutputStream all = new ByteArrayOutputStream();
        byte[] some = new byte[16384];
        try {
            for (int count; (count = in.read(some)) > 0;) all.write(some, 0, count);
        } catch (IOException broken) {
            Log.w("DroidBridge", "cannot read a picture", broken);
            return null;
        }
        return decodeByteArray(all.toByteArray(), 0, all.size(), options);
    }

    public static Bitmap decodeFile(String path) { return decodeFile(path, null); }
    public static Bitmap decodeFile(String path, Options options) {
        try (InputStream in = new FileInputStream(path)) {
            return decodeStream(in, null, options);
        } catch (IOException missing) {
            Log.w("DroidBridge", "cannot read a picture", missing);
            return null;
        }
    }

    public static Bitmap decodeResource(Resources resources, int id) { return decodeResource(resources, id, null); }
    public static Bitmap decodeResource(Resources resources, int id, Options options) {
        try (InputStream in = resources.openRawResource(id)) {
            return decodeStream(in, null, options);
        } catch (IOException | Resources.NotFoundException missing) {
            Log.w("DroidBridge", "cannot read a picture", missing);
            return null;
        }
    }
    public static Bitmap decodeResourceStream(Resources resources, TypedValue value, InputStream in, Rect padding, Options options) {
        return decodeStream(in, padding, options);
    }
}
