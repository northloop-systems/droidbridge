package android.hardware.input;

import android.os.Handler;
import android.view.InputDevice;

/** The devices never change while an app runs. */
public final class InputManager {
    public interface InputDeviceListener {
        void onInputDeviceAdded(int device);
        void onInputDeviceRemoved(int device);
        void onInputDeviceChanged(int device);
    }

    InputManager() { }

    public int[] getInputDeviceIds() { return InputDevice.getDeviceIds(); }
    public InputDevice getInputDevice(int id) { return InputDevice.getDevice(id); }
    public void registerInputDeviceListener(InputDeviceListener listener, Handler handler) { }
    public void unregisterInputDeviceListener(InputDeviceListener listener) { }
}
