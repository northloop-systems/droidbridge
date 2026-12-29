package android.net;

import java.io.IOException;
import java.net.DatagramSocket;
import java.net.InetAddress;
import java.net.Socket;
import java.net.URL;
import java.net.URLConnection;
import java.net.UnknownHostException;
import javax.net.SocketFactory;

/** The computer's network. There is only this one. */
public class Network {
    private static final int ID = 100;

    Network() { }

    public InetAddress getByName(String host) throws UnknownHostException { return InetAddress.getByName(host); }
    public InetAddress[] getAllByName(String host) throws UnknownHostException { return InetAddress.getAllByName(host); }
    public URLConnection openConnection(URL url) throws IOException { return url.openConnection(); }
    public SocketFactory getSocketFactory() { return SocketFactory.getDefault(); }
    public void bindSocket(Socket socket) { }
    public void bindSocket(DatagramSocket socket) { }
    public long getNetworkHandle() { return ((long) ID << 32) | 0xcafed00dL; }

    @Override public boolean equals(Object other) { return other instanceof Network; }
    @Override public int hashCode() { return ID; }
    @Override public String toString() { return Integer.toString(ID); }
}
