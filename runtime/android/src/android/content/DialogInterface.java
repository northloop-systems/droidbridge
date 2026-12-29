package android.content;

import android.view.KeyEvent;

public interface DialogInterface {
    int BUTTON_POSITIVE = -1;
    int BUTTON_NEGATIVE = -2;
    int BUTTON_NEUTRAL = -3;

    interface OnCancelListener { void onCancel(DialogInterface dialog); }
    interface OnDismissListener { void onDismiss(DialogInterface dialog); }
    interface OnClickListener { void onClick(DialogInterface dialog, int which); }
    interface OnShowListener { void onShow(DialogInterface dialog); }
    interface OnKeyListener { boolean onKey(DialogInterface dialog, int code, KeyEvent event); }

    void cancel();
    void dismiss();
}
