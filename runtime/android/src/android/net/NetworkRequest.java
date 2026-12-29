package android.net;

/** Which kind of network an app would like. It gets the only one there is. */
public class NetworkRequest {
    NetworkRequest() { }

    public static class Builder {
        public Builder() { }
        public Builder(NetworkRequest like) { }
        public Builder addCapability(int kind) { return this; }
        public Builder removeCapability(int kind) { return this; }
        public Builder addTransportType(int kind) { return this; }
        public Builder removeTransportType(int kind) { return this; }
        public NetworkRequest build() { return new NetworkRequest(); }
    }
}
