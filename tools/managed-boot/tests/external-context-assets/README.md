This independently authored signed launcher fixture tests the separate
`(Landroid/content/Context;)I` entry descriptor in the explicit authenticated
native-assets profile. The host validates the **actual current** attached
Activity, Application or managed base Context rather than accepting any
Context wrapper. The guest can look up only `getAssets()` on the scoped
argument class token, then invoke that one exact no-argument object-return
method. The host HotSpot JVM performs the real lookup and invocation and
validates the returned real open package-owned AssetManager before returning
the scope receipt. All other methods and generalized reflection are rejected.
The native scope closes on DeleteLocalRef or callback return, and the manager
token, class token and method token retire. Actual signed split reads go to
the existing authenticated asset broker. Null, foreign or retired objects,
off-owner-thread use, missing scoped lookup, stale method tokens and wrong
method/descriptor requests cannot yield a successful publication.

This is a limited Context asset retrieval capability, not general JNI object
returns, not arbitrary platform reflection or filesystem access, and not
support for every Android Context subtype. No original application material
is used.
