package org.northloop.storage;

import android.app.Activity;
import android.content.SharedPreferences;
import android.os.Bundle;
import android.view.View;
import java.io.*;

public final class StorageActivity extends Activity {
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        try {
            SharedPreferences prefs = getSharedPreferences("state", MODE_PRIVATE);
            if (prefs != getApplicationContext().getSharedPreferences("state", MODE_PRIVATE))
                throw new AssertionError("preferences are not shared");
            int prior = prefs.getInt("launch", 0);
            File marker = new File(getCacheDir(), "marker");
            if (prior == 0) {
                if (!marker.createNewFile()) throw new AssertionError("stale cache");
                try (FileOutputStream out = openFileOutput("data", MODE_PRIVATE)) { out.write(41); }
                if (!prefs.edit().putString("message", "saved").commit()) throw new AssertionError("commit");
            } else {
                if (prior != 1 || !marker.isFile() || !"saved".equals(prefs.getString("message", null)))
                    throw new AssertionError("lost state");
                try (FileInputStream in = getApplication().openFileInput("data")) {
                    if (in.read() != 41 || in.read() != -1) throw new AssertionError("file contents");
                }
                try (FileOutputStream out = openFileOutput("data", MODE_APPEND)) { out.write(42); }
            }
            if (!new File(getFilesDir(), "data").isFile()) throw new AssertionError("files directory");
            prefs.edit().putInt("launch", prior + 1).apply();
            if (prefs.getInt("launch", -1) != prior + 1) throw new AssertionError("apply visibility");
            setContentView(new View(this));
        } catch (IOException e) { throw new IllegalStateException(e); }
    }
}
