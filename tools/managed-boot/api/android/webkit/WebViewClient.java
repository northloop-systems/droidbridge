package android.webkit;

/** Public navigation-policy and resource-error callbacks for the offline view. */
public class WebViewClient {
    public static final int ERROR_UNKNOWN = -1;
    public static final int ERROR_CONNECT = -6;
    public static final int ERROR_BAD_URL = -12;
    public static final int ERROR_UNSUPPORTED_SCHEME = -10;

    @Deprecated
    public boolean shouldOverrideUrlLoading(WebView view, String url) {
        return false;
    }

    public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
        return shouldOverrideUrlLoading(view, request.getUrl().toString());
    }

    @Deprecated
    public void onReceivedError(WebView view, int errorCode, String description, String failingUrl) { }

    public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
        if (request.isForMainFrame()) {
            onReceivedError(view, error.getErrorCode(), error.getDescription().toString(),
                            request.getUrl().toString());
        }
    }
}
