package android.webkit;

import android.content.Context;
import android.net.Uri;
import android.widget.AbsoluteLayout;
import java.util.Collections;
import java.util.Map;
import java.util.Objects;

/** Headless WebView shell. There is no renderer, navigation engine, or network transport. */
public class WebView extends AbsoluteLayout {
    private final Thread owner = Thread.currentThread();
    private WebViewClient client = new WebViewClient();
    private boolean destroyed;
    private boolean deliveringError;

    public WebView(Context context) {
        super(context);
    }

    public void setWebViewClient(WebViewClient client) {
        checkActive();
        this.client = Objects.requireNonNull(client, "client");
    }

    public WebViewClient getWebViewClient() {
        checkActive();
        return client;
    }

    public void loadUrl(String url) {
        checkActive();
        Objects.requireNonNull(url, "url");
        if (deliveringError) throw new IllegalStateException("recursive WebView navigation is unsupported");
        if (url.length() > 8192) throw new IllegalArgumentException("WebView URL too long");

        // Application-initiated loadUrl does not invoke shouldOverrideUrlLoading.
        // Dispatch only a failure; there is no page, renderer, or I/O to start or finish.
        int colon = url.indexOf(':');
        String scheme = colon < 0 ? "" : url.substring(0, colon);
        int code;
        String reason;
        if (scheme.equalsIgnoreCase("http") || scheme.equalsIgnoreCase("https")) {
            code = WebViewClient.ERROR_CONNECT;
            reason = "DroidBridge WebView networking is unavailable";
        } else if (scheme.isEmpty()) {
            code = WebViewClient.ERROR_BAD_URL;
            reason = "WebView URL requires a scheme";
        } else {
            code = WebViewClient.ERROR_UNSUPPORTED_SCHEME;
            reason = "DroidBridge WebView has no content renderer";
        }
        deliveringError = true;
        try {
            client.onReceivedError(this, new Request(url), new Failure(code, reason));
        } finally {
            deliveringError = false;
        }
    }

    public void loadData(String data, String mimeType, String encoding) {
        checkActive();
        throw new UnsupportedOperationException("DroidBridge WebView has no content renderer");
    }

    public void destroy() {
        checkThread();
        if (isAttachedToWindow() || getParent() != null)
            throw new IllegalStateException("remove WebView before destroy");
        destroyed = true;
        client = null;
    }

    private void checkThread() {
        if (Thread.currentThread() != owner) throw new IllegalStateException("WebView owner thread required");
    }

    private void checkActive() {
        checkThread();
        if (destroyed) throw new IllegalStateException("WebView is destroyed");
    }

    private static final class Request implements WebResourceRequest {
        private final Uri url;
        Request(String text) { url = new RequestUri(text); }
        public Uri getUrl() { return url; }
        public boolean isForMainFrame() { return true; }
        public boolean isRedirect() { return false; }
        public boolean hasGesture() { return false; }
        public String getMethod() { return "GET"; }
        public Map<String, String> getRequestHeaders() { return Collections.emptyMap(); }
    }

    private static final class RequestUri extends Uri {
        private final String text;
        RequestUri(String text) { this.text = text; }
        @Override public String toString() { return text; }
    }

    private static final class Failure extends WebResourceError {
        private final int code;
        private final String reason;
        Failure(int code, String reason) { this.code = code; this.reason = reason; }
        public int getErrorCode() { return code; }
        public CharSequence getDescription() { return reason; }
    }
}
