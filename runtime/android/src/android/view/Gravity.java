package android.view;

/** Where in its room something goes. For each direction there are bits for its two ends. */
public class Gravity {
    public static final int NO_GRAVITY = 0;
    public static final int CENTER_HORIZONTAL = 0x01;
    public static final int LEFT = 0x03;
    public static final int RIGHT = 0x05;
    public static final int FILL_HORIZONTAL = 0x07;
    public static final int HORIZONTAL_GRAVITY_MASK = 0x07;
    public static final int CENTER_VERTICAL = 0x10;
    public static final int TOP = 0x30;
    public static final int BOTTOM = 0x50;
    public static final int FILL_VERTICAL = 0x70;
    public static final int VERTICAL_GRAVITY_MASK = 0x70;
    public static final int CENTER = CENTER_HORIZONTAL | CENTER_VERTICAL;
    public static final int FILL = FILL_HORIZONTAL | FILL_VERTICAL;
    public static final int START = 0x00800003;
    public static final int END = 0x00800005;
}
