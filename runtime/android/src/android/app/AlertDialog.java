package android.app;

import android.content.Context;
import android.content.DialogInterface;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.List;

/** A dialog with a message, up to three buttons and maybe a view or a list of the app's. */
public class AlertDialog extends Dialog implements DialogInterface {
    private static final int BUTTON_COUNT = 3;
    /** {@code android.R.id.message} and {@code button1} to {@code button3}. */
    private static final int MESSAGE_ID = 0x0102000b, BUTTON_ID = 0x01020019;
    private final TextView message;
    private final Button[] buttons = new Button[BUTTON_COUNT];
    private final List<Button> items = new ArrayList<>();
    private View view;
    private boolean built;

    @SuppressWarnings("this-escape") // The buttons only keep it.
    protected AlertDialog(Context context) {
        super(context);
        message = new TextView(context);
        message.setId(MESSAGE_ID);
        for (int i = 0; i < BUTTON_COUNT; i++) {
            buttons[i] = new Button(context);
            buttons[i].setId(BUTTON_ID + i);
            buttons[i].setVisibility(View.GONE);
        }
    }
    protected AlertDialog(Context context, int theme) { this(context); }
    @SuppressWarnings("this-escape")
    protected AlertDialog(Context context, boolean cancelable, OnCancelListener listener) {
        this(context);
        setCancelable(cancelable);
        setOnCancelListener(listener);
    }

    public void setMessage(CharSequence value) { message.setText(value); }
    public void setView(View value) { view = value; }
    public Button getButton(int which) { return which < 0 && which >= -BUTTON_COUNT && built ? buttons[-1 - which] : null; }
    public void setButton(int which, CharSequence text, OnClickListener listener) {
        int place = -1 - which;
        if (place < 0 || place >= BUTTON_COUNT) throw new IllegalArgumentException("Button does not exist");
        set(buttons[place], which, text, listener);
        buttons[place].setVisibility(text == null || text.length() == 0 ? View.GONE : View.VISIBLE);
    }
    private void set(Button button, int which, CharSequence text, OnClickListener listener) {
        button.setText(text);
        button.setOnClickListener(pressed -> {
            if (listener != null) listener.onClick(this, which);
            dismiss();
        });
    }

    @Override public void create() {
        if (!built) {
            built = true;
            FrameLayout all = new FrameLayout(getContext());
            all.addView(message);
            if (view != null) {
                if (view.getParent() instanceof ViewGroup) ((ViewGroup) view.getParent()).removeView(view);
                all.addView(view);
            }
            for (Button each : items) all.addView(each);
            for (Button each : buttons) all.addView(each);
            setContentView(all);
        }
        super.create();
    }

    public static class Builder {
        private final Context context;
        private final AlertDialog dialog;

        public Builder(Context context) { this(context, 0); }
        public Builder(Context context, int theme) {
            this.context = context;
            dialog = new AlertDialog(context, theme);
        }

        public Context getContext() { return context; }
        public Builder setTitle(CharSequence title) { dialog.setTitle(title); return this; }
        public Builder setTitle(int id) { return setTitle(context.getText(id)); }
        public Builder setMessage(CharSequence message) { dialog.setMessage(message); return this; }
        public Builder setMessage(int id) { return setMessage(context.getText(id)); }
        public Builder setView(View view) { dialog.setView(view); return this; }
        public Builder setItems(CharSequence[] items, DialogInterface.OnClickListener listener) {
            dialog.items.clear();
            for (int i = 0; i < items.length; i++) {
                Button item = new Button(context);
                dialog.set(item, i, items[i], listener);
                dialog.items.add(item);
            }
            return this;
        }
        public Builder setPositiveButton(CharSequence text, DialogInterface.OnClickListener listener) { return button(DialogInterface.BUTTON_POSITIVE, text, listener); }
        public Builder setPositiveButton(int id, DialogInterface.OnClickListener listener) { return setPositiveButton(context.getText(id), listener); }
        public Builder setNegativeButton(CharSequence text, DialogInterface.OnClickListener listener) { return button(DialogInterface.BUTTON_NEGATIVE, text, listener); }
        public Builder setNegativeButton(int id, DialogInterface.OnClickListener listener) { return setNegativeButton(context.getText(id), listener); }
        public Builder setNeutralButton(CharSequence text, DialogInterface.OnClickListener listener) { return button(DialogInterface.BUTTON_NEUTRAL, text, listener); }
        public Builder setNeutralButton(int id, DialogInterface.OnClickListener listener) { return setNeutralButton(context.getText(id), listener); }
        private Builder button(int which, CharSequence text, DialogInterface.OnClickListener listener) {
            dialog.setButton(which, text, listener);
            return this;
        }
        public Builder setCancelable(boolean allowed) { dialog.setCancelable(allowed); return this; }
        public Builder setOnCancelListener(DialogInterface.OnCancelListener listener) { dialog.setOnCancelListener(listener); return this; }
        public Builder setOnDismissListener(DialogInterface.OnDismissListener listener) { dialog.setOnDismissListener(listener); return this; }
        public Builder setOnKeyListener(DialogInterface.OnKeyListener listener) { dialog.setOnKeyListener(listener); return this; }
        public AlertDialog create() { return dialog; }
        public AlertDialog show() { dialog.show(); return dialog; }
    }
}
