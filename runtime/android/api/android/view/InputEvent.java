package android.view;

/** Shared type for single-device input delivered in the managed process. */
public abstract class InputEvent {
    InputEvent() { }
    public abstract int getSource();
    public boolean isFromSource(int source) { return (getSource() & source) == source; }
}
