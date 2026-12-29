package android.os;

/** An object that other programs could call. Here only the app itself does. */
public class Binder implements IBinder {
    private IInterface owner;
    private String name;

    public Binder() { }
    public Binder(String name) { this.name = name; }

    public void attachInterface(IInterface owner, String name) {
        this.owner = owner;
        this.name = name;
    }
    @Override public String getInterfaceDescriptor() { return name; }
    @Override public IInterface queryLocalInterface(String wanted) { return name != null && name.equals(wanted) ? owner : null; }
    @Override public boolean isBinderAlive() { return true; }
    @Override public boolean pingBinder() { return true; }
    /** It ends when the app does. */
    @Override public void linkToDeath(DeathRecipient recipient, int flags) { }
    @Override public boolean unlinkToDeath(DeathRecipient recipient, int flags) { return true; }

    @Override public final boolean transact(int code, Parcel data, Parcel reply, int flags) throws RemoteException {
        return onTransact(code, data, reply, flags);
    }
    protected boolean onTransact(int code, Parcel data, Parcel reply, int flags) throws RemoteException { return false; }

    public static int getCallingUid() { return Process.myUid(); }
    public static int getCallingPid() { return Process.myPid(); }
    public static long clearCallingIdentity() { return 0; }
    public static void restoreCallingIdentity(long token) { }
}
