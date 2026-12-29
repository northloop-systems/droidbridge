package android.app;

import android.content.ContentProvider;
import android.content.BroadcastReceiver;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import java.lang.reflect.InvocationTargetException;

/** Creates the app's components. An app may bring its own. */
public class AppComponentFactory {
    public ClassLoader instantiateClassLoader(ClassLoader loader, ApplicationInfo info) { return loader; }

    public Application instantiateApplication(ClassLoader loader, String name)
            throws InstantiationException, IllegalAccessException, ClassNotFoundException {
        return ddbInstantiate(loader, name, Application.class);
    }

    public ContentProvider instantiateProvider(ClassLoader loader, String name)
            throws InstantiationException, IllegalAccessException, ClassNotFoundException {
        return ddbInstantiate(loader, name, ContentProvider.class);
    }

    public BroadcastReceiver instantiateReceiver(ClassLoader loader, String name, Intent intent)
            throws InstantiationException, IllegalAccessException, ClassNotFoundException {
        return ddbInstantiate(loader, name, BroadcastReceiver.class);
    }

    public Service instantiateService(ClassLoader loader, String name, Intent intent)
            throws InstantiationException, IllegalAccessException, ClassNotFoundException {
        return ddbInstantiate(loader, name, Service.class);
    }

    public Activity instantiateActivity(ClassLoader loader, String name, Intent intent)
            throws InstantiationException, IllegalAccessException, ClassNotFoundException {
        return ddbInstantiate(loader, name, Activity.class);
    }

    public static <T> T ddbInstantiate(ClassLoader loader, String name, Class<T> component)
            throws InstantiationException, IllegalAccessException, ClassNotFoundException {
        try {
            Class<?> type = Class.forName(name, false, loader);
            if (!component.isAssignableFrom(type)) throw new InstantiationException("wrong Android component type: " + name);
            return type.asSubclass(component).getConstructor().newInstance();
        } catch (InvocationTargetException error) {
            throw new IllegalStateException("Android component constructor failed: " + name, error.getCause());
        } catch (NoSuchMethodException error) {
            throw new InstantiationException("no public Android component constructor: " + name);
        }
    }
}
