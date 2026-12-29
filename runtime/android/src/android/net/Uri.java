package android.net;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Objects;
import java.util.Set;

/** An address. Its parts are as they came, and only decoded for who asks. */
public abstract class Uri implements Comparable<Uri> {
    private static final String UNRESERVED = "_-!.~'()*";
    private static final int HEX = 16;

    public static final Uri EMPTY = new Parts(null, null, null, "", null, null);

    /** The only kind there is. */
    private static final class Parts extends Uri {
        private final String scheme, opaque, authority, path, query, fragment;

        /** All encoded. Those with an opaque part have no authority, path and query. */
        Parts(String scheme, String opaque, String authority, String path, String query, String fragment) {
            this.scheme = scheme;
            this.opaque = opaque;
            this.authority = authority;
            this.path = path;
            this.query = query;
            this.fragment = fragment;
        }

        @Override public boolean isHierarchical() { return opaque == null; }
        @Override public boolean isRelative() { return scheme == null; }
        @Override public String getScheme() { return scheme; }
        @Override public String getEncodedSchemeSpecificPart() {
            if (opaque != null) return opaque;
            return (authority == null ? "" : "//" + authority) + (path == null ? "" : path) + (query == null ? "" : "?" + query);
        }
        @Override public String getSchemeSpecificPart() { return decode(getEncodedSchemeSpecificPart()); }
        @Override public String getEncodedAuthority() { return authority; }
        @Override public String getAuthority() { return decode(authority); }
        @Override public String getEncodedPath() { return path; }
        @Override public String getPath() { return decode(path); }
        @Override public String getEncodedQuery() { return query; }
        @Override public String getQuery() { return decode(query); }
        @Override public String getEncodedFragment() { return fragment; }
        @Override public String getFragment() { return decode(fragment); }

        private int userEnd() { return authority == null ? -1 : authority.lastIndexOf('@'); }
        @Override public String getEncodedUserInfo() { return userEnd() < 0 ? null : authority.substring(0, userEnd()); }
        @Override public String getUserInfo() { return decode(getEncodedUserInfo()); }
        /** Where the colon before the port is, or -1. */
        private int portStart() {
            if (authority == null) return -1;
            int colon = authority.lastIndexOf(':');
            return colon > userEnd() && authority.indexOf(']', colon) < 0 ? colon : -1;
        }
        @Override public String getHost() {
            if (authority == null) return null;
            return decode(authority.substring(userEnd() + 1, portStart() < 0 ? authority.length() : portStart()));
        }
        @Override public int getPort() {
            try {
                return portStart() < 0 ? -1 : Integer.parseInt(authority.substring(portStart() + 1));
            } catch (NumberFormatException none) {
                return -1;
            }
        }

        @Override public List<String> getPathSegments() {
            List<String> all = new ArrayList<>();
            if (path != null) for (String part : path.split("/")) if (!part.isEmpty()) all.add(decode(part));
            return Collections.unmodifiableList(all);
        }
        @Override public String getLastPathSegment() {
            List<String> all = getPathSegments();
            return all.isEmpty() ? null : all.get(all.size() - 1);
        }
        @Override public Builder buildUpon() {
            Builder builder = new Builder();
            builder.scheme = scheme;
            builder.opaque = opaque;
            builder.authority = authority;
            builder.path = path;
            builder.query = query;
            builder.fragment = fragment;
            return builder;
        }
        @Override public String toString() {
            return (scheme == null ? "" : scheme + ":") + getEncodedSchemeSpecificPart() + (fragment == null ? "" : "#" + fragment);
        }
    }

    public static final class Builder {
        private String scheme, opaque, authority, path, query, fragment;

        public Builder scheme(String value) { scheme = value; return this; }
        public Builder encodedOpaquePart(String value) { opaque = value; return this; }
        public Builder opaquePart(String value) { return encodedOpaquePart(encode(value)); }
        public Builder encodedAuthority(String value) { opaque = null; authority = value; return this; }
        public Builder authority(String value) { return encodedAuthority(encode(value, "@:[]")); }
        public Builder encodedPath(String value) { opaque = null; path = value; return this; }
        public Builder path(String value) { return encodedPath(encode(value, "/")); }
        public Builder encodedQuery(String value) { opaque = null; query = value; return this; }
        public Builder query(String value) { return encodedQuery(encode(value)); }
        public Builder encodedFragment(String value) { fragment = value; return this; }
        public Builder fragment(String value) { return encodedFragment(encode(value)); }
        public Builder clearQuery() { return encodedQuery(null); }

        public Builder appendEncodedPath(String part) {
            String before = path == null ? "" : path;
            boolean ends = before.endsWith("/"), starts = part.startsWith("/");
            if (before.isEmpty()) return encodedPath(starts ? part : "/" + part);
            return encodedPath(before + (ends || starts ? "" : "/") + (ends && starts ? part.substring(1) : part));
        }
        public Builder appendPath(String part) { return appendEncodedPath(encode(part)); }
        public Builder appendQueryParameter(String name, String value) {
            String one = encode(name) + "=" + encode(value);
            return encodedQuery(query == null || query.isEmpty() ? one : query + "&" + one);
        }

        public Uri build() {
            if (opaque != null) {
                if (scheme == null) throw new UnsupportedOperationException("An opaque URI must have a scheme.");
                return new Parts(scheme, opaque, null, null, null, fragment);
            }
            boolean whole = (scheme != null || authority != null) && path != null && !path.isEmpty() && !path.startsWith("/");
            return new Parts(scheme, null, authority, whole ? "/" + path : path == null ? "" : path, query, fragment);
        }
        @Override public String toString() { return build().toString(); }
    }

    public static Uri parse(String text) {
        int hash = text.indexOf('#');
        String fragment = hash < 0 ? null : text.substring(hash + 1);
        String rest = hash < 0 ? text : text.substring(0, hash);
        int colon = rest.indexOf(':');
        int slash = rest.indexOf('/');
        String scheme = colon < 0 || slash >= 0 && slash < colon ? null : rest.substring(0, colon);
        if (scheme != null) rest = rest.substring(colon + 1);
        if (scheme != null && !rest.startsWith("/")) return new Parts(scheme, rest, null, null, null, fragment);
        int question = rest.indexOf('?');
        String query = question < 0 ? null : rest.substring(question + 1);
        if (question >= 0) rest = rest.substring(0, question);
        String authority = null;
        if (rest.startsWith("//")) {
            int end = rest.indexOf('/', 2);
            authority = end < 0 ? rest.substring(2) : rest.substring(2, end);
            rest = end < 0 ? "" : rest.substring(end);
        }
        return new Parts(scheme, null, authority, rest, query, fragment);
    }
    public static Uri fromFile(File file) { return new Parts("file", null, "", encode(file.getAbsolutePath(), "/"), null, null); }
    public static Uri fromParts(String scheme, String part, String fragment) {
        return new Parts(Objects.requireNonNull(scheme, "scheme"), encode(Objects.requireNonNull(part, "ssp")), null, null, null, encode(fragment));
    }
    public static Uri withAppendedPath(Uri base, String part) { return base.buildUpon().appendEncodedPath(part).build(); }

    public abstract boolean isHierarchical();
    public boolean isOpaque() { return !isHierarchical(); }
    public abstract boolean isRelative();
    public boolean isAbsolute() { return !isRelative(); }
    public abstract String getScheme();
    public abstract String getSchemeSpecificPart();
    public abstract String getEncodedSchemeSpecificPart();
    public abstract String getAuthority();
    public abstract String getEncodedAuthority();
    public abstract String getUserInfo();
    public abstract String getEncodedUserInfo();
    public abstract String getHost();
    public abstract int getPort();
    public abstract String getPath();
    public abstract String getEncodedPath();
    public abstract String getQuery();
    public abstract String getEncodedQuery();
    public abstract String getFragment();
    public abstract String getEncodedFragment();
    public abstract List<String> getPathSegments();
    public abstract String getLastPathSegment();
    public abstract Builder buildUpon();
    @Override public abstract String toString();

    private String[] parameters() {
        if (isOpaque()) throw new UnsupportedOperationException("This isn't a hierarchical URI.");
        return getEncodedQuery() == null ? new String[0] : getEncodedQuery().split("&");
    }
    private static String part(String parameter, boolean value) {
        int equals = parameter.indexOf('=');
        String text = equals < 0 ? value ? "" : parameter : value ? parameter.substring(equals + 1) : parameter.substring(0, equals);
        return value ? decode(text.replace('+', ' ')) : decode(text);
    }
    public Set<String> getQueryParameterNames() {
        Set<String> names = new LinkedHashSet<>();
        for (String parameter : parameters()) if (!parameter.isEmpty()) names.add(part(parameter, false));
        return Collections.unmodifiableSet(names);
    }
    public List<String> getQueryParameters(String name) {
        List<String> values = new ArrayList<>();
        for (String parameter : parameters()) if (part(parameter, false).equals(name)) values.add(part(parameter, true));
        return Collections.unmodifiableList(values);
    }
    public String getQueryParameter(String name) {
        List<String> values = getQueryParameters(name);
        return values.isEmpty() ? null : values.get(0);
    }
    public boolean getBooleanQueryParameter(String name, boolean fallback) {
        String value = getQueryParameter(name);
        return value == null ? fallback : !value.equalsIgnoreCase("false") && !value.equals("0");
    }
    public Uri normalizeScheme() {
        return getScheme() == null ? this : buildUpon().scheme(getScheme().toLowerCase(Locale.ROOT)).build();
    }

    @Override public boolean equals(Object other) { return other instanceof Uri && other.toString().equals(toString()); }
    @Override public int hashCode() { return toString().hashCode(); }
    @Override public int compareTo(Uri other) { return toString().compareTo(other.toString()); }

    public static String encode(String text) { return encode(text, null); }
    public static String encode(String text, String allowed) {
        if (text == null) return null;
        StringBuilder out = new StringBuilder();
        for (byte each : text.getBytes(StandardCharsets.UTF_8)) {
            char letter = (char) (each & 0xff);
            boolean plain = letter >= 'a' && letter <= 'z' || letter >= 'A' && letter <= 'Z' || letter >= '0' && letter <= '9'
                    || UNRESERVED.indexOf(letter) >= 0 || letter < 128 && allowed != null && allowed.indexOf(letter) >= 0;
            if (plain) out.append(letter);
            else out.append(String.format("%%%02X", (int) letter));
        }
        return out.toString();
    }
    public static String decode(String text) {
        if (text == null || text.indexOf('%') < 0) return text;
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] all = text.getBytes(StandardCharsets.UTF_8);
        for (int at = 0; at < all.length; at++) {
            int high = all[at] == '%' && at + 2 < all.length ? Character.digit(all[at + 1], HEX) : -1;
            int low = high < 0 ? -1 : Character.digit(all[at + 2], HEX);
            if (low < 0) {
                out.write(all[at]);
                continue;
            }
            out.write(high << 4 | low);
            at += 2;
        }
        return new String(out.toByteArray(), StandardCharsets.UTF_8);
    }
}
