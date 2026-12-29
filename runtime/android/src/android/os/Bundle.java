package android.os;

import java.io.Serializable;
import java.util.ArrayList;

/** Values never leave the app, so they stay the same objects. */
@SuppressWarnings("unchecked") // As in Android, a list may have other things in it than the app asks for.
public final class Bundle extends BaseBundle implements Parcelable {
    public static final Bundle EMPTY = new Bundle();

    public Bundle() { }
    public Bundle(int capacity) { }
    public Bundle(Bundle source) { putAll(source); }

    public void putAll(Bundle source) { values.putAll(source.values); }
    @Override public int describeContents() { return 0; }
    @Override public void writeToParcel(Parcel target, int flags) { throw new UnsupportedOperationException("there is no other program"); }

    public void putByte(String key, byte value) { values.put(key, value); }
    public byte getByte(String key) { return getByte(key, (byte) 0); }
    public Byte getByte(String key, byte fallback) { return typed(Byte.class, key, fallback); }
    public void putChar(String key, char value) { values.put(key, value); }
    public char getChar(String key) { return getChar(key, (char) 0); }
    public char getChar(String key, char fallback) { return typed(Character.class, key, fallback); }
    public void putShort(String key, short value) { values.put(key, value); }
    public short getShort(String key) { return getShort(key, (short) 0); }
    public short getShort(String key, short fallback) { return typed(Short.class, key, fallback); }
    public void putFloat(String key, float value) { values.put(key, value); }
    public float getFloat(String key) { return getFloat(key, 0f); }
    public float getFloat(String key, float fallback) { return typed(Float.class, key, fallback); }
    public void putByteArray(String key, byte[] value) { values.put(key, value); }
    public byte[] getByteArray(String key) { return typed(byte[].class, key, null); }
    public void putCharArray(String key, char[] value) { values.put(key, value); }
    public char[] getCharArray(String key) { return typed(char[].class, key, null); }
    public void putShortArray(String key, short[] value) { values.put(key, value); }
    public short[] getShortArray(String key) { return typed(short[].class, key, null); }
    public void putFloatArray(String key, float[] value) { values.put(key, value); }
    public float[] getFloatArray(String key) { return typed(float[].class, key, null); }
    public void putCharSequence(String key, CharSequence value) { values.put(key, value); }
    public CharSequence getCharSequence(String key) { return typed(CharSequence.class, key, null); }
    public CharSequence getCharSequence(String key, CharSequence fallback) { return typed(CharSequence.class, key, fallback); }
    public void putCharSequenceArray(String key, CharSequence[] value) { values.put(key, value); }
    public CharSequence[] getCharSequenceArray(String key) { return typed(CharSequence[].class, key, null); }
    public void putBundle(String key, Bundle value) { values.put(key, value); }
    public Bundle getBundle(String key) { return typed(Bundle.class, key, null); }
    public void putStringArrayList(String key, ArrayList<String> value) { values.put(key, value); }
    public ArrayList<String> getStringArrayList(String key) { return typed(ArrayList.class, key, null); }
    public void putIntegerArrayList(String key, ArrayList<Integer> value) { values.put(key, value); }
    public ArrayList<Integer> getIntegerArrayList(String key) { return typed(ArrayList.class, key, null); }
    public void putCharSequenceArrayList(String key, ArrayList<CharSequence> value) { values.put(key, value); }
    public ArrayList<CharSequence> getCharSequenceArrayList(String key) { return typed(ArrayList.class, key, null); }
    public void putSerializable(String key, Serializable value) { values.put(key, value); }
    public Serializable getSerializable(String key) { return typed(Serializable.class, key, null); }
    public <T extends Serializable> T getSerializable(String key, Class<T> type) { return typed(type, key, null); }
    public void putParcelable(String key, Parcelable value) { values.put(key, value); }
    public <T extends Parcelable> T getParcelable(String key) { return (T) typed(Parcelable.class, key, null); }
    public <T> T getParcelable(String key, Class<T> type) { return typed(type, key, null); }
    public void putParcelableArray(String key, Parcelable[] value) { values.put(key, value); }
    public Parcelable[] getParcelableArray(String key) { return typed(Parcelable[].class, key, null); }
    public void putParcelableArrayList(String key, ArrayList<? extends Parcelable> value) { values.put(key, value); }
    public <T extends Parcelable> ArrayList<T> getParcelableArrayList(String key) { return typed(ArrayList.class, key, null); }
}
