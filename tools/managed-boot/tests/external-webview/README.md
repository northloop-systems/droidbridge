# Offline WebViewClient contract

This headless subset supports WebView construction, client registration, default
navigation-policy methods and modern/legacy main-frame error callbacks.
An explicit loadUrl emits a deterministic error without opening network or local
files, and loadData refuses without a content backend. No HTML, JavaScript,
page rendering, navigation history, browser providers, interception, cookies
or content success are implemented. Error callbacks run synchronously on the
view's owner thread; app-initiated loads do not invoke URL override callbacks.

Semantics references: [WebViewClient](https://developer.android.com/reference/android/webkit/WebViewClient),
[AOSP Android 15 WebViewClient](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-15.0.0_r1/core/java/android/webkit/WebViewClient.java).

Run run.sh with the same SDK, Android jar, DEX translator, package reader and
renderer arguments as the external support fixture. The 32×24 frame is drawn by
the signed application's normal Android Canvas only after callback assertions;
it is not WebView content.
