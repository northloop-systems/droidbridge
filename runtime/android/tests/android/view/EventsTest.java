package android.view;

import android.hardware.input.InputManager;
import ddb.runtime.TestApp;
import ddb.testing.Check;
import java.util.ArrayList;
import java.util.List;

final class EventsTest {
    private static final int SECOND_DOWN = 5, TWO = KeyEvent.KEYCODE_0 + 2, Q = KeyEvent.KEYCODE_A + 16, SLASH = 76;

    private static MotionEvent.PointerProperties pointer(int id) {
        MotionEvent.PointerProperties made = new MotionEvent.PointerProperties();
        made.id = id;
        made.toolType = MotionEvent.TOOL_TYPE_FINGER;
        return made;
    }
    private static MotionEvent.PointerCoords place(float x, float y) {
        MotionEvent.PointerCoords made = new MotionEvent.PointerCoords();
        made.x = x;
        made.y = y;
        return made;
    }

    static void anEventMayHaveMoreFingers() {
        MotionEvent.PointerCoords second = place(3, 4);
        MotionEvent event = MotionEvent.obtain(1, 2, SECOND_DOWN | 1 << MotionEvent.ACTION_POINTER_INDEX_SHIFT, 2, new MotionEvent.PointerProperties[] {pointer(7), pointer(9)},
                new MotionEvent.PointerCoords[] {place(1, 2), second}, 0, 0, 1, 1, InputDevice.DDB_SCREEN, 0, InputDevice.SOURCE_TOUCHSCREEN, 0);
        second.x = 100;
        Check.equal(List.of(2, SECOND_DOWN, 1, 9, 1, -1), List.of(event.getPointerCount(), event.getActionMasked(), event.getActionIndex(), event.getPointerId(1), event.findPointerIndex(9), event.findPointerIndex(1)));
        Check.equal(List.of(1f, 2f, 3f, 4f), List.of(event.getX(), event.getY(), event.getX(1), event.getY(1)));
        Check.that(event.isFromSource(InputDevice.SOURCE_TOUCHSCREEN) && !event.isFromSource(InputDevice.SOURCE_MOUSE) && event.getDevice() == InputDevice.getDevice(InputDevice.DDB_SCREEN), "from the screen");
        Check.fails(IllegalArgumentException.class, "at least 1", () -> MotionEvent.obtain(1, 2, 0, 0, null, null, 0, 0, 1, 1, 0, 0, 0, 0));
    }

    static void movingAnEventKeepsWhereItIsOnTheScreen() {
        MotionEvent event = MotionEvent.obtain(1, 2, MotionEvent.ACTION_MOVE, 10, 20, 0), copy = MotionEvent.obtain(event);
        event.offsetLocation(-4, -5);
        Check.equal(List.of(6f, 15f, 10f, 20f), List.of(event.getX(), event.getY(), event.getRawX(), event.getRawY()));
        event.setLocation(1, 1);
        Check.equal(List.of(1f, 1f, 10f, 20f, 10f), List.of(event.getX(), event.getY(), event.getRawX(), event.getRawY(), copy.getX()));
    }

    static void anAxisIsAPartOfThePlace() {
        MotionEvent.PointerCoords place = place(1, 2);
        place.setAxisValue(MotionEvent.AXIS_X, 5);
        place.setAxisValue(MotionEvent.AXIS_VSCROLL, 3);
        MotionEvent.PointerCoords copy = new MotionEvent.PointerCoords(place);
        place.setAxisValue(MotionEvent.AXIS_VSCROLL, 0);
        Check.equal(List.of(5f, 2f, 3f, 0f), List.of(copy.x, copy.getAxisValue(MotionEvent.AXIS_Y), copy.getAxisValue(MotionEvent.AXIS_VSCROLL), place.getAxisValue(MotionEvent.AXIS_VSCROLL)));
        Check.fails(IllegalArgumentException.class, "Axis", () -> place.setAxisValue(-1, 0));
    }

    static void keysHaveTheLettersOfAnAmericanKeyboard() {
        int shift = KeyEvent.META_SHIFT_ON, caps = KeyEvent.META_CAPS_LOCK_ON;
        List<Integer> found = new ArrayList<>();
        for (int[] each : new int[][] {{Q, 0}, {Q, shift}, {Q, caps}, {Q, shift | caps}, {TWO, 0}, {TWO, shift},
                {KeyEvent.KEYCODE_NUMPAD_0 + 3, 0}, {SLASH, 0}, {SLASH, shift}, {KeyEvent.KEYCODE_COMMA, 0}, {KeyEvent.KEYCODE_PERIOD, shift}, {KeyEvent.KEYCODE_SPACE, 0},
                {Q, KeyEvent.META_CTRL_ON}, {KeyEvent.KEYCODE_ESCAPE, 0}}) found.add(new KeyEvent(0, 0, KeyEvent.ACTION_DOWN, each[0], 0, each[1]).getUnicodeChar());
        Check.equal("qQQq2@3/?,> ".chars().boxed().toList(), found.subList(0, 12));
        Check.equal(List.of(0, 0), found.subList(12, 14));
        KeyEvent seven = new KeyEvent(KeyEvent.ACTION_DOWN, (KeyEvent.KEYCODE_0 + 7));
        Check.that(seven.getNumber() == '7' && seven.isPrintingKey() && new KeyEvent(0, KeyEvent.KEYCODE_A + 6).getDisplayLabel() == 'G', "what is printed on them");
    }

    static void theUsersOwnKeyboardComesFirst() {
        KeyEvent typed = KeyEvent.ddbTyped(1, 2, KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_Z - 1, 0, 0, 'z');
        Check.equal(List.of((int) 'z', (int) 'Y', InputDevice.DDB_KEYBOARD), List.of(typed.getUnicodeChar(), typed.getUnicodeChar(KeyEvent.META_SHIFT_ON), typed.getDeviceId()));
        KeyEvent later = KeyEvent.changeTimeRepeat(typed, 5, 2);
        Check.equal(List.of((int) 'z', 5L, 2, 1L), List.of(later.getUnicodeChar(), later.getEventTime(), later.getRepeatCount(), later.getDownTime()));
        Check.equal(List.of(KeyEvent.KEYCODE_BACK, 0), List.of(typed.ddbAs(KeyEvent.KEYCODE_BACK).getKeyCode(), typed.ddbAs(KeyEvent.KEYCODE_BACK).getUnicodeChar()));
    }

    static void keysReachTheRightMethod() {
        List<String> heard = new ArrayList<>();
        KeyEvent.Callback all = new KeyEvent.Callback() {
            @Override public boolean onKeyDown(int code, KeyEvent event) { heard.add("down"); event.startTracking(); return true; }
            @Override public boolean onKeyUp(int code, KeyEvent event) { heard.add("up"); return false; }
            @Override public boolean onKeyLongPress(int code, KeyEvent event) { heard.add("long"); return true; }
            @Override public boolean onKeyMultiple(int code, int count, KeyEvent event) { heard.add("many " + count); return true; }
        };
        KeyEvent held = KeyEvent.changeFlags(new KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_A), KeyEvent.FLAG_LONG_PRESS);
        Check.that(held.dispatch(all) && held.dispatch(all) && !KeyEvent.changeAction(held, KeyEvent.ACTION_UP).dispatch(all) && new KeyEvent(0, 0, 2, 0, 3).dispatch(all), "what it says");
        Check.equal(List.of("down", "long", "up", "many 3"), heard);
    }

    static void thereAreThreeDevices() {
        InputManager manager = (InputManager) TestApp.start().getSystemService("input");
        Check.equal(List.of(1, 2, 3), java.util.Arrays.stream(manager.getInputDeviceIds()).boxed().toList());
        InputDevice keys = manager.getInputDevice(InputDevice.DDB_KEYBOARD);
        Check.that(keys.supportsSource(InputDevice.SOURCE_KEYBOARD) && keys.getKeyboardType() == InputDevice.KEYBOARD_TYPE_ALPHABETIC && keys.isExternal() && !keys.isVirtual(), "a keyboard");
        Check.equal(new boolean[] {true, false}, keys.hasKeys(KeyEvent.KEYCODE_A, 96));
        Check.equal(new boolean[] {true, false}, KeyCharacterMap.deviceHasKeys(new int[] {KeyEvent.KEYCODE_A, 96}));
        Check.that(!InputDevice.getDevice(InputDevice.DDB_SCREEN).hasKeys(KeyEvent.KEYCODE_A)[0] && InputDevice.getDevice(9) == null, "no others");
    }
}
