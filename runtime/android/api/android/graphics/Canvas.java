package android.graphics;

import java.util.Locale;

public final class Canvas {
    private static final int MAX_OPS = 32;
    private final StringBuilder frame = new StringBuilder("DDB_FRAME 1 32 24\n");
    private int ops;
    private boolean finished;

    public void drawColor(int color) {
        command("CLEAR " + rgb(color));
    }

    public void drawRect(float left, float top, float right, float bottom, Paint paint) {
        command("RECT " + coord(left) + " " + coord(top) + " " + coord(right) + " "
                + coord(bottom) + " " + rgb(paint.getColor()));
    }

    public String ddbFinish() {
        if (finished) throw new IllegalStateException("frame already finished");
        finished = true;
        return frame.append("END\n").toString();
    }

    private void command(String value) {
        if (finished || ops == MAX_OPS) throw new IllegalStateException("fixture frame budget exceeded");
        ops++;
        frame.append(value).append('\n');
    }

    private static int coord(float value) {
        if (!Float.isFinite(value) || value != (int) value || value < 0 || value > 32) {
            throw new IllegalArgumentException("fixture supports integral canvas coordinates only");
        }
        return (int) value;
    }

    private static String rgb(int color) {
        if ((color >>> 24) != 255) throw new IllegalArgumentException("fixture supports opaque colors only");
        return String.format(Locale.ROOT, "%06x", color & 0x00ffffff);
    }
}
