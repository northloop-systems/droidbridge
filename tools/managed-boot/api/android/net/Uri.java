package android.net;

import java.net.URI;
import java.util.Objects;

/** Immutable strict URI syntax/value handling only: no content access, IPC, or networking. */
public abstract class Uri {
    public static Uri parse(String value) { return new Parsed(value); }
    public String getScheme() { throw new UnsupportedOperationException("URI components unavailable for raw error request"); }
    public String getEncodedAuthority() { throw new UnsupportedOperationException("URI components unavailable for raw error request"); }
    public String getAuthority() { throw new UnsupportedOperationException("URI components unavailable for raw error request"); }
    public String getHost() { throw new UnsupportedOperationException("URI components unavailable for raw error request"); }
    public int getPort() { throw new UnsupportedOperationException("URI components unavailable for raw error request"); }
    public String getEncodedPath() { throw new UnsupportedOperationException("URI components unavailable for raw error request"); }
    public String getPath() { throw new UnsupportedOperationException("URI components unavailable for raw error request"); }
    public String getEncodedQuery() { throw new UnsupportedOperationException("URI components unavailable for raw error request"); }
    public String getQuery() { throw new UnsupportedOperationException("URI components unavailable for raw error request"); }
    public String getEncodedFragment() { throw new UnsupportedOperationException("URI components unavailable for raw error request"); }
    public String getFragment() { throw new UnsupportedOperationException("URI components unavailable for raw error request"); }
    public String getEncodedSchemeSpecificPart() { throw new UnsupportedOperationException("URI components unavailable for raw error request"); }
    public String getSchemeSpecificPart() { throw new UnsupportedOperationException("URI components unavailable for raw error request"); }
    public boolean isAbsolute() { throw new UnsupportedOperationException("URI components unavailable for raw error request"); }
    public boolean isHierarchical() { throw new UnsupportedOperationException("URI components unavailable for raw error request"); }
    public boolean isRelative() { return !isAbsolute(); }
    public boolean isOpaque() { return !isHierarchical(); }

    private static final class Parsed extends Uri {
        private final String source;
        private final URI uri;
        Parsed(String source) {
            this.source = Objects.requireNonNull(source, "URI string");
            if (source.length() > 8192) throw new IllegalArgumentException("URI length limit");
            uri = URI.create(source);
        }
        @Override public String getScheme() { return uri.getScheme(); }
        @Override public String getEncodedAuthority() { return uri.getRawAuthority(); }
        @Override public String getAuthority() { return uri.getAuthority(); }
        @Override public String getHost() { return uri.getHost(); }
        @Override public int getPort() { return uri.getPort(); }
        @Override public String getEncodedPath() { return uri.getRawPath(); }
        @Override public String getPath() { return uri.getPath(); }
        @Override public String getEncodedQuery() { return uri.getRawQuery(); }
        @Override public String getQuery() { return uri.getQuery(); }
        @Override public String getEncodedFragment() { return uri.getRawFragment(); }
        @Override public String getFragment() { return uri.getFragment(); }
        @Override public String getEncodedSchemeSpecificPart() { return uri.getRawSchemeSpecificPart(); }
        @Override public String getSchemeSpecificPart() { return uri.getSchemeSpecificPart(); }
        @Override public boolean isAbsolute() { return uri.isAbsolute(); }
        @Override public boolean isHierarchical() { return !uri.isOpaque(); }
        @Override public String toString() { return source; }
        @Override public boolean equals(Object other) { return other instanceof Parsed && source.equals(((Parsed) other).source); }
        @Override public int hashCode() { return source.hashCode(); }
    }
}
