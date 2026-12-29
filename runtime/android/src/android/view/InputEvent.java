package android.view;

public abstract class InputEvent {
    InputEvent() { }
    public abstract int getSource();
    public boolean isFromSource(int source) { return (getSource() & source) == source; }
}
