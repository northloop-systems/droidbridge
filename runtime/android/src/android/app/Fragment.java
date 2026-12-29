package android.app;

import android.content.Context;
import android.content.res.Resources;
import android.os.Bundle;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;

/** A part of an Activity that follows its life. It cannot show anything. */
public class Fragment {
    Activity host;
    FragmentManager manager;
    String tag;
    int state = FragmentManager.NONE;
    boolean added;
    private Bundle arguments;

    public final Activity getActivity() { return host; }
    public Context getContext() { return host; }
    public final FragmentManager getFragmentManager() { return manager; }
    public final String getTag() { return tag; }
    public final int getId() { return 0; }
    public final boolean isAdded() { return host != null && added; }
    public final boolean isResumed() { return state == FragmentManager.RESUMED; }
    public View getView() { return null; }
    public final Resources getResources() {
        if (host == null) throw new IllegalStateException("Fragment not attached");
        return host.getResources();
    }
    public void setArguments(Bundle value) {
        if (manager != null) throw new IllegalStateException("Fragment already added");
        arguments = value;
    }
    public final Bundle getArguments() { return arguments; }

    public void onAttach(Context context) { if (context instanceof Activity) onAttach((Activity) context); }
    @Deprecated public void onAttach(Activity activity) { }
    public void onCreate(Bundle state) { }
    public View onCreateView(LayoutInflater inflater, ViewGroup container, Bundle state) { return null; }
    public void onActivityCreated(Bundle state) { }
    public void onStart() { }
    public void onResume() { }
    public void onPause() { }
    public void onStop() { }
    public void onDestroyView() { }
    public void onDestroy() { }
    public void onDetach() { }
    public void onSaveInstanceState(Bundle state) { }
}
