package android.text;

/** Hears of each change of a text that it marks. */
public interface TextWatcher extends NoCopySpan {
    void beforeTextChanged(CharSequence text, int start, int count, int after);
    void onTextChanged(CharSequence text, int start, int before, int count);
    void afterTextChanged(Editable text);
}
