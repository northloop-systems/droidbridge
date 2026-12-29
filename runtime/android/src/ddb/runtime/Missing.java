package ddb.runtime;

import java.util.Collections;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;

/** Says what of Android an app uses that is not there yet. The build calls this in all that it adds. */
public final class Missing {
    private static final int MOST = 2000;
    private static final Set<String> SAID = Collections.newSetFromMap(new ConcurrentHashMap<>());

    private Missing() { }

    /** Each only once: an app may use something in every frame. */
    public static void used(String name) {
        if (!SAID.contains(name) && SAID.size() < MOST && SAID.add(name)) System.err.println("DDB does not have " + name);
    }
}
