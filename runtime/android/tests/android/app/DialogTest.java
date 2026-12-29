package android.app;

import android.content.DialogInterface;
import android.text.Html;
import android.view.View;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.TextView;
import ddb.runtime.TestApp;
import ddb.testing.Check;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

final class DialogTest {
    /** The pieces of text with their links, and then the buttons. */
    private static List<List<String>> read(Dialog dialog) {
        List<String> pieces = new ArrayList<>(), labels = new ArrayList<>();
        List<View> buttons = new ArrayList<>();
        dialog.ddbRead(pieces, buttons);
        for (View each : buttons) labels.add(((TextView) each).getText().toString());
        return Arrays.asList(pieces, labels);
    }

    static void showsItsTextsAndButtons() {
        List<String> events = new ArrayList<>();
        AlertDialog dialog = new AlertDialog.Builder(TestApp.context()).setTitle("Title").setMessage(Html.fromHtml("See <a href='https://a.example'>this</a>")).setCancelable(true)
                .setPositiveButton("Yes", (which, button) -> events.add("pressed " + button)).setNegativeButton("No", null).setNeutralButton(null, null)
                .setOnCancelListener(which -> events.add("cancelled")).setOnDismissListener(which -> events.add("dismissed")).create();
        Check.that(dialog.getButton(DialogInterface.BUTTON_POSITIVE) == null, "it has no buttons yet");
        dialog.cancel();
        Check.equal(Arrays.asList(), events);
        dialog.show();
        dialog.show();
        Check.that(dialog.isShowing(), "it is there");
        Check.equal(Arrays.asList(Arrays.asList("See ", "", "this", "https://a.example", "\n", ""), Arrays.asList("Yes", "No")), read(dialog));
        dialog.cancel();
        Check.that(!dialog.isShowing(), "it is gone");
        Check.equal(Arrays.asList("cancelled", "dismissed"), events);

        events.clear();
        dialog.show();
        dialog.getButton(DialogInterface.BUTTON_POSITIVE).performClick();
        Check.that(!dialog.isShowing(), "a button closes it");
        Check.equal(Arrays.asList("pressed -1", "dismissed"), events);

        Check.fails(IllegalArgumentException.class, "does not exist", () -> dialog.setButton(1, "text", null));
        dialog.setButton(DialogInterface.BUTTON_NEUTRAL, "Later", null);
        dialog.setMessage(null);
        Check.equal(Arrays.asList(Arrays.asList(), Arrays.asList("Yes", "No", "Later")), read(dialog));
    }

    static void hasTheAppsOwnViews() {
        FrameLayout own = new FrameLayout(TestApp.context());
        TextView hidden = new TextView(TestApp.context());
        hidden.setText("hidden");
        hidden.setVisibility(View.INVISIBLE);
        Button button = new Button(TestApp.context());
        button.setText("Press");
        own.addView(hidden);
        own.addView(button);
        AlertDialog dialog = new AlertDialog.Builder(TestApp.context()).setView(own).show();
        Check.equal(Arrays.asList(Arrays.asList(), Arrays.asList("Press")), read(dialog));
        dialog.dismiss();
        AlertDialog again = new AlertDialog.Builder(TestApp.context()).setView(own).create();
        again.show();
        Check.that(own.getRootView() == again.getWindow().getDecorView(), "the view moved to the other dialog");
    }

    static void listsAreButtonsToo() {
        List<Integer> chosen = new ArrayList<>();
        AlertDialog dialog = new AlertDialog.Builder(TestApp.context()).setItems(new CharSequence[] {"one", "two"}, (which, item) -> chosen.add(item)).show();
        List<View> buttons = new ArrayList<>();
        dialog.ddbRead(new ArrayList<>(), buttons);
        buttons.get(1).performClick();
        Check.equal(Arrays.asList(1), chosen);
        Check.that(!dialog.isShowing(), "choosing closes it");
    }
}
