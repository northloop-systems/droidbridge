package android.view;

import android.os.Parcelable;

/** Something that the user did with a device. */
public abstract class InputEvent implements Parcelable {
    InputEvent() { }
    public abstract int getDeviceId();
    public abstract int getSource();
    public abstract void setSource(int source);
    public abstract long getEventTime();
    public final InputDevice getDevice() { return InputDevice.getDevice(getDeviceId()); }
    public boolean isFromSource(int source) { return (getSource() & source) == source; }
    @Override public int describeContents() { return 0; }
}
