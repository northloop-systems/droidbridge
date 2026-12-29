package android.webkit;

import android.content.Context;
import android.widget.FrameLayout;
import ddb.runtime.TestApp;
import ddb.testing.Check;
import java.util.List;

final class WebViewTest {
    @SuppressWarnings("deprecation")
    private static final class Client extends WebViewClient {
        String seen;
        @Override public void onReceivedError(WebView view, int code, String description, String url) {
            seen = code + " " + url;
            Check.fails(IllegalStateException.class, "recursive", () -> view.loadUrl("http://again"));
        }
    }

    static void everyAddressFails() {
        Context context = TestApp.start();
        WebView view = new WebView(context);
        Client client = new Client();
        view.loadUrl("http://nobody.listens");
        view.setWebViewClient(client);
        Check.equal(client, view.getWebViewClient());
        for (String[] each : new String[][] {{"http://a", "-6"}, {"HTTPS://a", "-6"}, {"a.html", "-12"}, {"file:///a", "-10"}, {"", "-12"}}) {
            view.loadUrl(each[0]);
            Check.equal(each[1] + " " + each[0], client.seen);
        }
        Check.fails(IllegalArgumentException.class, "too long", () -> view.loadUrl("x".repeat(8193)));
        Check.fails(NullPointerException.class, "url", () -> view.loadUrl(null));
        Check.fails(NullPointerException.class, "client", () -> view.setWebViewClient(null));
        Check.fails(UnsupportedOperationException.class, "no content renderer", () -> view.loadData("a", "text/plain", null));
    }

    static void theRequestIsOneOfTheAppItself() {
        WebView view = new WebView(TestApp.start());
        boolean[] seen = {false};
        view.setWebViewClient(new WebViewClient() {
            @Override public void onReceivedError(WebView same, WebResourceRequest request, WebResourceError error) {
                Check.equal(List.of("http://a", true, false, false, "GET", 0), List.of(request.getUrl().toString(), request.isForMainFrame(),
                        request.isRedirect(), request.hasGesture(), request.getMethod(), request.getRequestHeaders().size()));
                Check.that(error.getDescription().toString().contains("networking"), "it says why");
                Check.that(!shouldOverrideUrlLoading(same, request), "the app does not take it over");
                seen[0] = true;
            }
        });
        view.loadUrl("http://a");
        Check.that(seen[0], "the app heard of it");
    }

    static void isDestroyedOnce() {
        Context context = TestApp.start();
        WebView view = new WebView(context);
        FrameLayout group = new FrameLayout(context);
        group.addView(view);
        Check.fails(IllegalStateException.class, "remove WebView", view::destroy);
        group.removeView(view);
        view.destroy();
        Check.fails(IllegalStateException.class, "destroyed", () -> view.loadUrl("http://a"));
        Throwable[] failure = {null};
        Thread other = new Thread(view::destroy);
        other.setUncaughtExceptionHandler((thread, thrown) -> failure[0] = thrown);
        other.start();
        Check.join(other);
        Check.that(failure[0].getMessage().contains("owner thread"), "only its own thread: " + failure[0]);
    }
}
