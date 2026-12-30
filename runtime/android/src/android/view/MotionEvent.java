package android.view;

import android.os.Parcel;

/** What a pointer did, or the fingers on the screen. */
public final class MotionEvent extends InputEvent {
    public static final int ACTION_DOWN = 0;
    public static final int ACTION_UP = 1;
    public static final int ACTION_MOVE = 2;
    public static final int ACTION_CANCEL = 3;
    public static final int ACTION_HOVER_MOVE = 7;
    public static final int ACTION_SCROLL = 8;
    public static final int ACTION_HOVER_ENTER = 9;
    public static final int ACTION_HOVER_EXIT = 10;
    public static final int ACTION_MASK = 0xff;
    public static final int ACTION_POINTER_INDEX_MASK = 0xff00;
    public static final int ACTION_POINTER_INDEX_SHIFT = 8;
    public static final int AXIS_X = 0;
    public static final int AXIS_Y = 1;
    public static final int AXIS_PRESSURE = 2;
    public static final int AXIS_SIZE = 3;
    public static final int AXIS_TOUCH_MAJOR = 4;
    public static final int AXIS_TOUCH_MINOR = 5;
    public static final int AXIS_TOOL_MAJOR = 6;
    public static final int AXIS_TOOL_MINOR = 7;
    public static final int AXIS_ORIENTATION = 8;
    public static final int AXIS_VSCROLL = 9;
    public static final int BUTTON_PRIMARY = 1;
    public static final int TOOL_TYPE_UNKNOWN = 0;
    public static final int TOOL_TYPE_FINGER = 1;
    public static final int TOOL_TYPE_MOUSE = 3;
    public static final int INVALID_POINTER_ID = -1;

    public static final class PointerProperties {
        public int id;
        public int toolType;
        public PointerProperties() { clear(); }
        public PointerProperties(PointerProperties like) { copyFrom(like); }
        public void clear() {
            id = INVALID_POINTER_ID;
            toolType = TOOL_TYPE_UNKNOWN;
        }
        public void copyFrom(PointerProperties like) {
            id = like.id;
            toolType = like.toolType;
        }
    }
    public static final class PointerCoords {
        private static final int AXES = 64;
        /** Those that have no field, or null if all are zero. */
        private float[] others;
        public float x;
        public float y;
        public float pressure;
        public float size;
        public float touchMajor;
        public float touchMinor;
        public float toolMajor;
        public float toolMinor;
        public float orientation;

        public PointerCoords() { }
        public PointerCoords(PointerCoords like) { copyFrom(like); }
        public void clear() { copyFrom(new PointerCoords()); }
        public void copyFrom(PointerCoords like) {
            for (int axis = 0; axis < AXIS_VSCROLL; axis++) setAxisValue(axis, like.getAxisValue(axis));
            others = like.others == null ? null : like.others.clone();
        }
        public float getAxisValue(int axis) {
            switch (axis) {
                case AXIS_X: return x;
                case AXIS_Y: return y;
                case AXIS_PRESSURE: return pressure;
                case AXIS_SIZE: return size;
                case AXIS_TOUCH_MAJOR: return touchMajor;
                case AXIS_TOUCH_MINOR: return touchMinor;
                case AXIS_TOOL_MAJOR: return toolMajor;
                case AXIS_TOOL_MINOR: return toolMinor;
                case AXIS_ORIENTATION: return orientation;
                default: return others == null || axis < 0 || axis >= AXES ? 0 : others[axis];
            }
        }
        public void setAxisValue(int axis, float value) {
            switch (axis) {
                case AXIS_X: x = value; break;
                case AXIS_Y: y = value; break;
                case AXIS_PRESSURE: pressure = value; break;
                case AXIS_SIZE: size = value; break;
                case AXIS_TOUCH_MAJOR: touchMajor = value; break;
                case AXIS_TOUCH_MINOR: touchMinor = value; break;
                case AXIS_TOOL_MAJOR: toolMajor = value; break;
                case AXIS_TOOL_MINOR: toolMinor = value; break;
                case AXIS_ORIENTATION: orientation = value; break;
                default:
                    if (axis < 0 || axis >= AXES) throw new IllegalArgumentException("Axis out of range.");
                    if (others == null) others = new float[AXES];
                    others[axis] = value;
            }
        }
    }

    private final PointerProperties[] kinds;
    private final PointerCoords[] places;
    private final long downTime;
    private final long eventTime;
    private final int meta;
    private final int buttons;
    private final int device;
    private final int flags;
    private int action;
    private int edges;
    private int source;
    /** How far the view is from the corner of the screen. */
    private float shiftX;
    private float shiftY;

    private MotionEvent(long downTime, long eventTime, int action, PointerProperties[] kinds, PointerCoords[] places, int meta, int buttons, int device, int edges, int source, int flags) {
        this.downTime = downTime;
        this.eventTime = eventTime;
        this.action = action;
        this.kinds = kinds;
        this.places = places;
        this.meta = meta;
        this.buttons = buttons;
        this.device = device;
        this.edges = edges;
        this.source = source;
        this.flags = flags;
    }

    public static MotionEvent obtain(long downTime, long eventTime, int action, int count, PointerProperties[] kinds, PointerCoords[] places, int meta, int buttons,
            float precisionX, float precisionY, int device, int edges, int source, int flags) {
        if (count < 1) throw new IllegalArgumentException("pointerCount must be at least 1");
        PointerProperties[] ownKinds = new PointerProperties[count];
        PointerCoords[] ownPlaces = new PointerCoords[count];
        for (int i = 0; i < count; i++) {
            ownKinds[i] = new PointerProperties(kinds[i]);
            ownPlaces[i] = new PointerCoords(places[i]);
        }
        return new MotionEvent(downTime, eventTime, action, ownKinds, ownPlaces, meta, buttons, device, edges, source, flags);
    }
    @Deprecated public static MotionEvent obtain(long downTime, long eventTime, int action, int count, int[] ids, PointerCoords[] places, int meta,
            float precisionX, float precisionY, int device, int edges, int source, int flags) {
        PointerProperties[] kinds = new PointerProperties[count];
        for (int i = 0; i < count; i++) {
            kinds[i] = new PointerProperties();
            kinds[i].id = ids[i];
        }
        return obtain(downTime, eventTime, action, count, kinds, places, meta, 0, precisionX, precisionY, device, edges, source, flags);
    }
    public static MotionEvent obtain(long downTime, long eventTime, int action, float x, float y, float pressure, float size, int meta, float precisionX, float precisionY, int device, int edges) {
        PointerProperties kind = new PointerProperties();
        kind.id = 0;
        PointerCoords place = new PointerCoords();
        place.x = x;
        place.y = y;
        place.pressure = pressure;
        place.size = size;
        return new MotionEvent(downTime, eventTime, action, new PointerProperties[] {kind}, new PointerCoords[] {place}, meta, 0, device, edges, 0, 0);
    }
    @Deprecated public static MotionEvent obtain(long downTime, long eventTime, int action, int count, float x, float y, float pressure, float size, int meta, float precisionX, float precisionY,
            int device, int edges) {
        return obtain(downTime, eventTime, action, x, y, pressure, size, meta, precisionX, precisionY, device, edges);
    }
    public static MotionEvent obtain(long downTime, long eventTime, int action, float x, float y, int meta) { return obtain(downTime, eventTime, action, x, y, 1, 1, meta, 1, 1, 0, 0); }
    public static MotionEvent obtain(MotionEvent like) {
        MotionEvent made = obtain(like.downTime, like.eventTime, like.action, like.places.length, like.kinds, like.places, like.meta, like.buttons, 1, 1, like.device, like.edges, like.source, like.flags);
        made.shiftX = like.shiftX;
        made.shiftY = like.shiftY;
        return made;
    }
    public static MotionEvent obtainNoHistory(MotionEvent like) { return obtain(like); }

    /** What the user's pointer did. It touches the screen like a finger; without that it is a mouse. */
    public static MotionEvent ddbPointer(long down, long time, int action, float x, float y, float wheel) {
        boolean touches = action <= ACTION_CANCEL;
        PointerProperties kind = new PointerProperties();
        kind.id = 0;
        kind.toolType = touches ? TOOL_TYPE_FINGER : TOOL_TYPE_MOUSE;
        PointerCoords place = new PointerCoords();
        place.x = x;
        place.y = y;
        if (touches) place.pressure = place.size = 1;
        if (wheel != 0) place.setAxisValue(AXIS_VSCROLL, wheel);
        return new MotionEvent(down, time, action, new PointerProperties[] {kind}, new PointerCoords[] {place}, 0, 0, touches ? InputDevice.DDB_SCREEN : InputDevice.DDB_MOUSE, 0,
                touches ? InputDevice.SOURCE_TOUCHSCREEN : InputDevice.SOURCE_MOUSE, 0);
    }

    @Override public int getDeviceId() { return device; }
    @Override public int getSource() { return source; }
    @Override public void setSource(int value) { source = value; }
    @Override public long getEventTime() { return eventTime; }
    public long getEventTimeNanos() { return eventTime * 1_000_000; }
    public long getDownTime() { return downTime; }
    public int getAction() { return action; }
    public void setAction(int value) { action = value; }
    public int getActionMasked() { return action & ACTION_MASK; }
    public int getActionIndex() { return (action & ACTION_POINTER_INDEX_MASK) >> ACTION_POINTER_INDEX_SHIFT; }
    public int getActionButton() { return 0; }
    public int getFlags() { return flags; }
    public int getEdgeFlags() { return edges; }
    public void setEdgeFlags(int value) { edges = value; }
    public int getMetaState() { return meta; }
    public int getButtonState() { return buttons; }
    public boolean isButtonPressed(int button) { return button != 0 && (buttons & button) == button; }
    public int getClassification() { return 0; }

    public int getPointerCount() { return places.length; }
    public int getPointerId(int index) { return kinds[index].id; }
    public int getToolType(int index) { return kinds[index].toolType; }
    public int findPointerIndex(int id) {
        for (int i = 0; i < kinds.length; i++) if (kinds[i].id == id) return i;
        return -1;
    }
    public void getPointerCoords(int index, PointerCoords out) { out.copyFrom(places[index]); }
    public void getPointerProperties(int index, PointerProperties out) { out.copyFrom(kinds[index]); }

    public float getAxisValue(int axis) { return getAxisValue(axis, 0); }
    public float getAxisValue(int axis, int index) { return places[index].getAxisValue(axis); }
    public float getX() { return places[0].x; }
    public float getX(int index) { return places[index].x; }
    public float getY() { return places[0].y; }
    public float getY(int index) { return places[index].y; }
    public float getRawX() { return getRawX(0); }
    public float getRawX(int index) { return places[index].x + shiftX; }
    public float getRawY() { return getRawY(0); }
    public float getRawY(int index) { return places[index].y + shiftY; }
    public float getPressure() { return places[0].pressure; }
    public float getPressure(int index) { return places[index].pressure; }
    public float getSize() { return places[0].size; }
    public float getSize(int index) { return places[index].size; }
    public float getOrientation() { return places[0].orientation; }
    public float getOrientation(int index) { return places[index].orientation; }
    public float getTouchMajor() { return places[0].touchMajor; }
    public float getTouchMajor(int index) { return places[index].touchMajor; }
    public float getTouchMinor() { return places[0].touchMinor; }
    public float getTouchMinor(int index) { return places[index].touchMinor; }
    public float getToolMajor() { return places[0].toolMajor; }
    public float getToolMajor(int index) { return places[index].toolMajor; }
    public float getToolMinor() { return places[0].toolMinor; }
    public float getToolMinor(int index) { return places[index].toolMinor; }
    public float getXPrecision() { return 1; }
    public float getYPrecision() { return 1; }
    /** Each event has only where the pointer is now. */
    public int getHistorySize() { return 0; }

    public void offsetLocation(float byX, float byY) {
        for (PointerCoords each : places) {
            each.x += byX;
            each.y += byY;
        }
        shiftX -= byX;
        shiftY -= byY;
    }
    public void setLocation(float x, float y) { offsetLocation(x - getX(), y - getY()); }
    public void recycle() { }

    public static String actionToString(int action) {
        String[] names = {"ACTION_DOWN", "ACTION_UP", "ACTION_MOVE", "ACTION_CANCEL", "ACTION_OUTSIDE", "ACTION_POINTER_DOWN", "ACTION_POINTER_UP", "ACTION_HOVER_MOVE", "ACTION_SCROLL",
            "ACTION_HOVER_ENTER", "ACTION_HOVER_EXIT"};
        int kind = action & ACTION_MASK;
        String pointer = kind == 5 || kind == 6 ? "(" + (action >> ACTION_POINTER_INDEX_SHIFT) + ")" : "";
        return kind < names.length ? names[kind] + pointer : String.valueOf(action);
    }
    @Override public void writeToParcel(Parcel out, int kind) { throw new UnsupportedOperationException("no other app is there to read it"); }
    @Override public String toString() { return "MotionEvent { action=" + actionToString(action) + ", x=" + getX() + ", y=" + getY() + " }"; }
}
