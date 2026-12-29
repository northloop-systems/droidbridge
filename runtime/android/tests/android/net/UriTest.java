package android.net;

import ddb.testing.Check;
import java.io.File;
import java.util.Arrays;
import java.util.List;

final class UriTest {
    static void hasItsParts() {
        Uri uri = Uri.parse("https://me:pw@a.example:8080/x%20y/z?q=1+2&q=%263&empty&no=false#end%21");
        Check.equal(List.of("https", "me:pw@a.example:8080", "me:pw", "a.example", 8080, "/x y/z", "/x%20y/z", "end!", "z"), List.of(uri.getScheme(), uri.getAuthority(), uri.getUserInfo(), uri.getHost(),
                uri.getPort(), uri.getPath(), uri.getEncodedPath(), uri.getFragment(), uri.getLastPathSegment()));
        Check.equal(List.of("x y", "z"), uri.getPathSegments());
        Check.equal(List.of("1 2", "&3"), uri.getQueryParameters("q"));
        Check.equal(List.of("q", "empty", "no"), List.copyOf(uri.getQueryParameterNames()));
        Check.equal(Arrays.asList("", null), Arrays.asList(uri.getQueryParameter("empty"), uri.getQueryParameter("none")));
        Check.that(!uri.getBooleanQueryParameter("no", true) && uri.getBooleanQueryParameter("none", true) && uri.getBooleanQueryParameter("q", false), "switches");
        Check.that(uri.isHierarchical() && uri.isAbsolute(), "a whole one");
        Check.equal("https://me:pw@a.example:8080/x%20y/z?q=1+2&q=%263&empty&no=false#end%21", uri.buildUpon().build().toString());
    }
    static void partsMayBeMissing() {
        Uri mail = Uri.parse("mailto:a@b.example");
        Check.that(mail.isOpaque() && mail.getHost() == null && mail.getPath() == null, "it has no path");
        Check.equal("a@b.example", mail.getSchemeSpecificPart());
        Check.fails(UnsupportedOperationException.class, "hierarchical", () -> mail.getQueryParameter("a"));
        Uri relative = Uri.parse("a/b:c");
        Check.that(relative.isRelative() && relative.getAuthority() == null && relative.getPort() == -1, "only a path");
        Check.equal("a/b:c", relative.getPath());
        Check.equal(List.of("[::1]", -1), List.of(Uri.parse("http://[::1]").getHost(), Uri.parse("http://[::1]").getPort()));
        Check.equal(List.of("[::1]", 5), List.of(Uri.parse("http://[::1]:5/").getHost(), Uri.parse("http://[::1]:5/").getPort()));
        Check.equal(-1, Uri.parse("http://a:b/").getPort());
        Check.equal("a", Uri.parse("http://a?b").getHost());
    }
    static void isPutTogether() {
        Check.equal("https://a.example/b%20c/d%2Fe?f=g%26#h", new Uri.Builder().scheme("https").authority("a.example").path("b c").appendPath("d/e").appendQueryParameter("f", "g&").fragment("h").toString());
        Check.equal("content://a/b/c", Uri.withAppendedPath(Uri.parse("content://a/b/"), "/c").toString());
        Check.equal("file:///a%20b", Uri.fromFile(new File("/a b")).toString());
        Check.equal("tel:%2B1", Uri.fromParts("tel", "+1", null).toString());
        Check.equal("http://a", Uri.parse("HTTP://a").normalizeScheme().toString());
        Check.fails(UnsupportedOperationException.class, "scheme", () -> new Uri.Builder().opaquePart("a").build());
        Check.that(Uri.parse("a:b").equals(Uri.parse("a:b")) && Uri.parse("a:b").compareTo(Uri.parse("a:c")) < 0, "compared as text");
    }
    static void lettersAreEncoded() {
        Check.equal("%C3%A4%20a-_.~", Uri.encode("\u00e4 a-_.~"));
        Check.equal("a/b", Uri.encode("a/b", "/"));
        Check.equal("\u00e4%zz%", Uri.decode("%c3%A4%zz%"));
        Check.equal(null, Uri.encode(null));
    }
}
