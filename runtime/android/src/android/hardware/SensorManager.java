package android.hardware;

/** A computer has no sensors. */
public class SensorManager {
    public Sensor getDefaultSensor(int type) { return null; }
    public boolean registerListener(SensorEventListener listener, Sensor sensor, int rate) { return false; }
    public void unregisterListener(SensorEventListener listener) { }
}
