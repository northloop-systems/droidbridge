package android.text.style;

import android.content.Intent;
import android.net.Uri;
import android.view.View;

/** A link. */
public class URLSpan extends ClickableSpan {
    private final String url;

    public URLSpan(String url) { this.url = url; }
    public String getURL() { return url; }
    @Override public void onClick(View view) { view.getContext().startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url))); }
}
