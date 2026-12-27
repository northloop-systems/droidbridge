package ddb.runtime;

import android.app.Activity;
import android.graphics.Canvas;
import android.os.Bundle;
import android.view.MotionEvent;
import android.view.View;
import android.view.Window;
import android.view.WindowManager.LayoutParams;
import ddb.assets.AssetBackend;
import java.io.FileNotFoundException;

/** Exercise actual Activity input dispatch, including staging versus applied flags. */
public final class WindowInputTest {
    private static final String A = "A: http://schemas.android.com/apk/res/android:";
    private static final String PKG = "ddb.runtime";
    private static final class Backend implements AssetBackend {
        public AssetFile open(String name) throws FileNotFoundException { throw new FileNotFoundException(name); }
        public String[] list(String name) { return new String[0]; }
        public void close() { }
    }
    public static void main(String[] args) throws Exception {
        String manifest = String.join("\n", "  E: manifest (line=1)", "    A: package=\""+PKG+"\"",
            "      E: uses-sdk (line=2)", "        "+A+"minSdkVersion=29", "        "+A+"targetSdkVersion=35",
            "      E: application (line=3)", "          E: activity (line=4)",
            "            "+A+"name=\"ddb.runtime.WindowInputTest$TestActivity\"", "            "+A+"exported=true",
            "              E: intent-filter (line=5)", "                  E: action (line=6)",
            "                    "+A+"name=\"android.intent.action.MAIN\"", "                  E: category (line=7)",
            "                    "+A+"name=\"android.intent.category.LAUNCHER\"");
        String res="Binary APK\nPackage name="+PKG+" id=7f\n";
        StartupProfile profile=StartupProfile.parse(manifest,res);
        // Corrupt orientation metadata cannot be normalized to a valid request.
        try { StartupProfile.parse(manifest.replace(A+"exported=true",A+"exported=true\n            "+A+"screenOrientation=0x000000ff"),res); throw new AssertionError("bad orientation accepted"); }
        catch (IllegalArgumentException refused) { require(refused.getMessage().contains("screenOrientation"),"wrong parse refusal"); }
        String frame=ManagedProcess.run(profile,WindowInputTest.class.getClassLoader(),new Backend(),Activity::ddbBootOnce);
        require("DDB_FRAME 1 32 24\nCLEAR 112233\nEND\n".equals(frame),"frame mismatch");
        System.out.println("Actual Activity input gate, attribute staging and invalid orientation parser verified");
    }
    private static void require(boolean yes,String message) { if (!yes) throw new AssertionError(message); }
    public static final class TestActivity extends Activity {
        private int touches;
        @Override protected void onCreate(Bundle b) {
            super.onCreate(b);
            setContentView(new View(this) { @Override protected void onDraw(Canvas c) { c.drawColor(0xff112233); } });
        }
        @Override public boolean onTouchEvent(MotionEvent e) { touches++; return true; }
        @Override protected void onResume() {
            super.onResume();
            Window w=getWindow();
            MotionEvent event=new MotionEvent(MotionEvent.ACTION_DOWN,1,2);
            require(dispatchTouchEvent(event) && touches==1,"initial input");
            w.getAttributes().flags=LayoutParams.FLAG_NOT_TOUCHABLE;
            require(dispatchTouchEvent(event) && touches==2,"unapplied field altered dispatch");
            w.setAttributes(w.getAttributes());
            require(!dispatchTouchEvent(event) && touches==2,"applied flag did not suppress input");
            w.clearFlags(LayoutParams.FLAG_NOT_TOUCHABLE);
            require(dispatchTouchEvent(event) && touches==3,"clear did not restore input");
        }
    }
}
