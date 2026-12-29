package android.os;

import java.util.Arrays;
import java.util.Locale;

/** Languages, the best one first. */
public final class LocaleList {
    private static volatile LocaleList chosen;
    private final Locale[] list;

    public LocaleList(Locale... list) { this.list = list.clone(); }

    public static LocaleList getEmptyLocaleList() { return new LocaleList(); }
    public static LocaleList getDefault() {
        LocaleList own = chosen;
        return own != null ? own : new LocaleList(Locale.getDefault());
    }
    public static LocaleList getAdjustedDefault() { return getDefault(); }
    public static void setDefault(LocaleList value) {
        if (value.isEmpty()) throw new IllegalArgumentException("locales is empty");
        chosen = value;
        Locale.setDefault(value.get(0));
    }
    public static LocaleList forLanguageTags(String tags) {
        if (tags == null || tags.isEmpty()) return getEmptyLocaleList();
        return new LocaleList(Arrays.stream(tags.split(",")).map(Locale::forLanguageTag).toArray(Locale[]::new));
    }

    public Locale get(int at) { return at >= 0 && at < list.length ? list[at] : null; }
    public boolean isEmpty() { return list.length == 0; }
    public int size() { return list.length; }
    public int indexOf(Locale one) { return Arrays.asList(list).indexOf(one); }
    public String toLanguageTags() {
        StringBuilder out = new StringBuilder();
        for (Locale each : list) out.append(out.length() == 0 ? "" : ",").append(each.toLanguageTag());
        return out.toString();
    }
    /** The first of these that speaks a language which the app has. */
    public Locale getFirstMatch(String[] tags) {
        for (Locale each : list)
            for (String tag : tags) if (Locale.forLanguageTag(tag).getLanguage().equals(each.getLanguage())) return each;
        return get(0);
    }

    @Override public boolean equals(Object other) { return other instanceof LocaleList && Arrays.equals(list, ((LocaleList) other).list); }
    @Override public int hashCode() { return Arrays.hashCode(list); }
    @Override public String toString() { return Arrays.toString(list); }
}
