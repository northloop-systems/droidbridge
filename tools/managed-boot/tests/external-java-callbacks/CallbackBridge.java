package dev.ddb.external;
public final class CallbackBridge {
    private int state;
    public CallbackBridge(int initial) { state=initial; }
    public int readState() { return state; }
    public int mix(int value) { state ^= value; return state; }
    public void setState(int value) { state=value; }
    public void bump() { state++; }
    public static int staticValue() { return 99; }
    private int hidden() { return 91; }
    public int throwValue() { throw new IllegalStateException("authored callback exception"); }
    public int reenter() { return round(7); }
    public native int round(int value);
    public native int refuse(int caseId);
}
