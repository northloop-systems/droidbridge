package org.northloop.external;

import android.app.Activity;
import android.graphics.Canvas;
import android.os.Bundle;
import android.view.View;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.io.IOException;
import java.io.InputStream;

@SuppressWarnings("deprecation")
public final class ExternalActivity extends Activity {
    private int errors;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        final WebView view = new WebView(this);
        if (view.getContext() != this || view.getWebViewClient().shouldOverrideUrlLoading(view, "https://example.invalid/"))
            throw new AssertionError("WebView construction/default policy");
        if (refusalFixture()) {
            view.loadData("<p>unsupported</p>", "text/html", "UTF-8");
            throw new AssertionError("loadData unexpectedly succeeded");
        }
        final Thread owner = Thread.currentThread();
        final String https = "https://example.invalid/local-check";
        WebViewClient modern = new WebViewClient() {
            @Override public boolean shouldOverrideUrlLoading(WebView actual, WebResourceRequest request) {
                throw new AssertionError("loadUrl must not invoke the override callback");
            }
            @Override public void onReceivedError(WebView actual, WebResourceRequest request, WebResourceError error) {
                if (actual != view || Thread.currentThread() != owner || !request.isForMainFrame()
                    || request.isRedirect() || request.hasGesture() || !"GET".equals(request.getMethod())
                    || !request.getRequestHeaders().isEmpty() || !https.equals(request.getUrl().toString())
                    || error.getErrorCode() != ERROR_CONNECT || error.getDescription().length() == 0)
                    throw new AssertionError("incorrect modern WebView error");
                try {
                    view.loadUrl(https);
                    throw new AssertionError("accepted recursive navigation");
                } catch (IllegalStateException expected) { }
                WebViewClient legacyPolicy = new WebViewClient() {
                    @Override public boolean shouldOverrideUrlLoading(WebView actualView, String text) {
                        if (actualView != view || !https.equals(text)) throw new AssertionError("legacy policy arguments");
                        return true;
                    }
                    @Override public void onReceivedError(WebView actualView, int code, String message, String url) {
                        throw new AssertionError("subframe error called legacy main-frame callback");
                    }
                };
                if (!legacyPolicy.shouldOverrideUrlLoading(view, request))
                    throw new AssertionError("modern policy did not delegate to legacy");
                legacyPolicy.onReceivedError(view, new WebResourceRequest() {
                    public android.net.Uri getUrl() { return request.getUrl(); }
                    public boolean isForMainFrame() { return false; }
                    public boolean isRedirect() { return false; }
                    public boolean hasGesture() { return false; }
                    public String getMethod() { return "GET"; }
                    public java.util.Map<String, String> getRequestHeaders() { return request.getRequestHeaders(); }
                }, error);
                errors++;
            }
        };
        view.setWebViewClient(modern);
        if (view.getWebViewClient() != modern) throw new AssertionError("client identity");
        view.loadUrl(https);
        final boolean[] refusedThread = {false};
        Thread wrongThread = new Thread(new Runnable() {
            @Override public void run() {
                try {
                    view.loadUrl(https);
                } catch (IllegalStateException expected) {
                    refusedThread[0] = true;
                }
            }
        });
        wrongThread.start();
        try {
            wrongThread.join();
        } catch (InterruptedException failure) {
            throw new AssertionError(failure);
        }
        if (!refusedThread[0] || errors != 1) throw new AssertionError("foreign thread navigation was accepted");

        view.setWebViewClient(new WebViewClient() {
            @Override public void onReceivedError(WebView actual, int code, String description, String url) {
                if (actual != view || Thread.currentThread() != owner || description.isEmpty())
                    throw new AssertionError("incorrect legacy WebView error");
                if (errors == 1 && (code != ERROR_UNSUPPORTED_SCHEME || !"file:///not-opened".equals(url)))
                    throw new AssertionError("file URL was not refused");
                if (errors == 2 && (code != ERROR_BAD_URL || !"relative".equals(url)))
                    throw new AssertionError("relative URL was not refused");
                errors++;
            }
        });
        view.loadUrl("file:///not-opened");
        view.loadUrl("relative");
        try {
            view.loadData("<p>unsupported</p>", "text/html", "UTF-8");
            throw new AssertionError("accepted HTML with no renderer");
        } catch (UnsupportedOperationException expected) { }
        view.destroy();
        try {
            view.loadUrl(https);
            throw new AssertionError("destroyed view accepted navigation");
        } catch (IllegalStateException expected) { }
        if (errors != 3) throw new AssertionError("wrong WebView callback count");
        setContentView(new View(this) {
            @Override protected void onDraw(Canvas canvas) {
                canvas.drawColor(0xff172839);
            }
        });
    }

    private boolean refusalFixture() {
        try (InputStream input = getAssets().open("refusal.bin")) {
            return input.read() == 1;
        } catch (IOException failure) {
            throw new AssertionError(failure);
        }
    }
}
