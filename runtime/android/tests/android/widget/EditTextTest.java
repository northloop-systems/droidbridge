package android.widget;

import android.content.Context;
import android.text.Editable;
import android.text.InputFilter;
import android.text.Selection;
import android.text.TextWatcher;
import android.view.KeyEvent;
import android.view.MotionEvent;
import ddb.runtime.TestApp;
import ddb.testing.Check;
import java.util.ArrayList;
import java.util.List;

final class EditTextTest {
    private static final int SHIFT = KeyEvent.META_SHIFT_ON;

    private static boolean press(EditText into, int code, int meta) { return new KeyEvent(0, 0, KeyEvent.ACTION_DOWN, code, 0, meta).dispatch(into); }
    private static void type(EditText into, String letters) {
        letters.codePoints().forEach(letter -> Check.that(KeyEvent.ddbTyped(0, 0, KeyEvent.ACTION_DOWN, 0, 0, 0, letter).dispatch(into), "typed"));
    }
    /** The text, with [ and ] around what is selected. */
    private static String shown(EditText text) {
        int from = Math.min(text.getSelectionStart(), text.getSelectionEnd()), to = Math.max(text.getSelectionStart(), text.getSelectionEnd());
        String all = text.getText().toString();
        return all.substring(0, from) + "[" + all.substring(from, to) + "]" + all.substring(to);
    }

    static void theKeyboardWrites() {
        EditText text = new EditText(TestApp.start());
        type(text, "abc");
        Check.equal("abc[]", shown(text));
        press(text, KeyEvent.KEYCODE_DPAD_LEFT, 0);
        type(text, "x");
        Check.equal("abx[]c", shown(text));
        press(text, KeyEvent.KEYCODE_DEL, 0);
        press(text, KeyEvent.KEYCODE_FORWARD_DEL, 0);
        press(text, KeyEvent.KEYCODE_FORWARD_DEL, 0);
        Check.equal("ab[]", shown(text));
        press(text, KeyEvent.KEYCODE_ENTER, 0);
        press(text, KeyEvent.KEYCODE_Z, SHIFT);
        Check.equal("ab\nZ[]", shown(text));
        Check.that(!press(text, KeyEvent.KEYCODE_ESCAPE, 0) && !press(text, KeyEvent.KEYCODE_Z, KeyEvent.META_CTRL_ON), "others are not for the text");
        text.setEnabled(false);
        Check.that(!press(text, KeyEvent.KEYCODE_A, 0) && shown(text).equals("ab\nZ[]"), "nor is any while it is off");
    }

    static void aPartCanBeSelected() {
        EditText text = new EditText(TestApp.start());
        text.setText("one two");
        Check.equal("[]one two", shown(text));
        press(text, KeyEvent.KEYCODE_DPAD_LEFT, 0);
        press(text, KeyEvent.KEYCODE_MOVE_END, SHIFT);
        Check.equal("[one two]", shown(text));
        press(text, KeyEvent.KEYCODE_DPAD_RIGHT, 0);
        press(text, KeyEvent.KEYCODE_DPAD_RIGHT, 0);
        Check.equal("one two[]", shown(text));
        for (int i = 0; i < 3; i++) press(text, KeyEvent.KEYCODE_DPAD_LEFT, SHIFT);
        Check.that(shown(text).equals("one [two]") && text.hasSelection(), "backwards");
        type(text, "2");
        Check.that(shown(text).equals("one 2[]") && !text.hasSelection(), "in its place");
        press(text, KeyEvent.KEYCODE_A, KeyEvent.META_CTRL_ON);
        press(text, KeyEvent.KEYCODE_DEL, 0);
        press(text, KeyEvent.KEYCODE_DEL, 0);
        Check.equal("[]", shown(text));
        press(text, KeyEvent.KEYCODE_MOVE_HOME, 0);
        text.setText("abcd");
        text.setSelection(1, 3);
        press(text, KeyEvent.KEYCODE_DPAD_LEFT, 0);
        Check.equal("a[]bcd", shown(text));
        text.selectAll();
        Selection.removeSelection(text.getText());
        type(text, "x");
        Check.equal("x[]abcd", shown(text));
    }

    static void anEmojiIsOneLetter() {
        EditText text = new EditText(TestApp.start());
        type(text, "a\ud83d\ude00b");
        press(text, KeyEvent.KEYCODE_DPAD_LEFT, 0);
        press(text, KeyEvent.KEYCODE_DEL, 0);
        Check.equal("a[]b", shown(text));
    }

    static void filtersLetLessIn() {
        EditText text = new EditText(TestApp.start());
        text.setFilters(new InputFilter[] {new InputFilter.LengthFilter(3)});
        type(text, "abcd");
        Check.equal("abc[]", shown(text));
        text.setText("12345");
        Check.equal("123", text.getText().toString());
        Check.equal(1, text.getFilters().length);
    }

    static void listenersHearOfEachChange() {
        EditText text = new EditText(TestApp.start());
        List<String> heard = new ArrayList<>();
        TextWatcher watcher = new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence now, int start, int count, int after) { heard.add("before " + now + " " + start + " " + count + " " + after); }
            @Override public void onTextChanged(CharSequence now, int start, int before, int count) { heard.add("on " + now + " " + start + " " + before + " " + count); }
            @Override public void afterTextChanged(Editable now) { heard.add("after " + now); }
        };
        text.addTextChangedListener(watcher);
        type(text, "a");
        text.setText("bc");
        text.append("d");
        text.removeTextChangedListener(watcher);
        type(text, "e");
        Check.equal(List.of("before  0 0 1", "on a 0 0 1", "after a", "before a 0 1 2", "on bc 0 1 2", "after bc", "before bc 2 0 1", "on bcd 2 0 1", "after bcd"), heard);
        TextView label = new TextView(text.getContext());
        heard.clear();
        label.addTextChangedListener(watcher);
        label.setText("new");
        Check.equal(List.of("before  0 0 3", "on new 0 0 3", "after new"), heard);
    }

    static void enterSendsASingleLine() {
        Context context = TestApp.start();
        EditText text = new EditText(context);
        List<Object> heard = new ArrayList<>();
        text.setInputType(1);
        text.setImeOptions(4);
        Check.that(text.isSingleLine() && text.getInputType() == 1 && text.getImeOptions() == 4, "one line");
        press(text, KeyEvent.KEYCODE_ENTER, 0);
        text.setOnEditorActionListener((view, action, event) -> heard.add(event == null ? action : event.getKeyCode()));
        press(text, KeyEvent.KEYCODE_ENTER, 0);
        text.onEditorAction(4);
        Check.equal(List.of(KeyEvent.KEYCODE_ENTER, 4), heard);
        Check.equal("", text.getText().toString());
        text.setInputType(0x20001);
        Check.that(!text.isSingleLine(), "many lines");
        text.setSingleLine();
        Check.that(text.isSingleLine(), "one again");
    }

    static void aClickLetsItHearTheKeyboard() {
        EditText text = new EditText(TestApp.start());
        text.dispatchTouchEvent(MotionEvent.obtain(0, 0, MotionEvent.ACTION_DOWN, 0, 0, 0));
        Check.that(!text.isFocused(), "not yet");
        text.dispatchTouchEvent(MotionEvent.obtain(0, 1, MotionEvent.ACTION_UP, 0, 0, 0));
        Check.that(text.isFocused(), "now");
    }
}
