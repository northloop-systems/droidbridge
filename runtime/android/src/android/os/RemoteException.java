package android.os;

import android.util.AndroidException;

public class RemoteException extends AndroidException {
    private static final long serialVersionUID = 1L;
    public RemoteException() { }
    public RemoteException(String message) { super(message); }
}
