package android.os;

/** What an object of another program would be reached by. All of them are in this one. */
public interface IBinder {
    interface DeathRecipient {
        void binderDied();
    }

    String getInterfaceDescriptor() throws RemoteException;
    boolean isBinderAlive();
    boolean pingBinder();
    IInterface queryLocalInterface(String name);
    boolean transact(int code, Parcel data, Parcel reply, int flags) throws RemoteException;
    void linkToDeath(DeathRecipient recipient, int flags) throws RemoteException;
    boolean unlinkToDeath(DeathRecipient recipient, int flags);
}
