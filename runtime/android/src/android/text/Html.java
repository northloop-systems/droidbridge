package android.text;

import android.graphics.drawable.Drawable;
import android.text.style.StyleSpan;
import android.text.style.URLSpan;
import java.util.ArrayDeque;
import java.util.Deque;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.xml.sax.XMLReader;

/** Makes text of simple HTML: paragraphs, bold, italic and links. The rest leaves only its text. */
public class Html {
    public static final int FROM_HTML_MODE_LEGACY = 0;
    public static final int FROM_HTML_MODE_COMPACT = 63;
    private static final int BOLD = 1, ITALIC = 2;
    private static final Pattern PART = Pattern.compile("<!--.*?-->|<(/?)([a-zA-Z][a-zA-Z0-9]*)([^>]*)>|&(#?[a-zA-Z0-9]+);|\\s+|[^<&\\s]+|.", Pattern.DOTALL);
    private static final Pattern LINK = Pattern.compile("(?i)\\bhref\\s*=\\s*(?:\"([^\"]*)\"|'([^']*)'|(\\S+))");

    public interface ImageGetter { Drawable getDrawable(String source); }
    public interface TagHandler { void handleTag(boolean opening, String tag, Editable output, XMLReader reader); }

    private static final class Open {
        final String tag;
        final int start;
        final Object mark;
        Open(String tag, int start, Object mark) {
            this.tag = tag;
            this.start = start;
            this.mark = mark;
        }
    }

    private Html() { }

    public static Spanned fromHtml(String source) { return fromHtml(source, FROM_HTML_MODE_LEGACY); }
    public static Spanned fromHtml(String source, int flags) { return fromHtml(source, flags, null, null); }
    public static Spanned fromHtml(String source, ImageGetter images, TagHandler tags) { return fromHtml(source, FROM_HTML_MODE_LEGACY, images, tags); }
    public static Spanned fromHtml(String source, int flags, ImageGetter images, TagHandler tags) {
        SpannableStringBuilder out = new SpannableStringBuilder();
        Deque<Open> open = new ArrayDeque<>();
        for (Matcher part = PART.matcher(source); part.find();) {
            String tag = part.group(2), entity = part.group(4), text = part.group();
            if (text.startsWith("<!--")) continue;
            if (tag != null) {
                if (part.group(1).isEmpty()) open(out, open, tag.toLowerCase(java.util.Locale.ROOT), part.group(3));
                else close(out, open, tag.toLowerCase(java.util.Locale.ROOT));
            } else if (entity != null) out.append(character(entity, text));
            else if (Character.isWhitespace(text.charAt(0)) && text.charAt(0) != 0xa0) {
                if (out.length() != 0 && !Character.isWhitespace(out.charAt(out.length() - 1))) out.append(' ');
            } else out.append(text);
        }
        return out;
    }

    private static boolean isBlock(String tag) { return tag.matches("p|div|h[1-6]|ul|ol|blockquote"); }

    private static void open(SpannableStringBuilder out, Deque<Open> open, String tag, String attributes) {
        Object mark = null;
        switch (tag) {
            case "br": out.append('\n'); return;
            case "li": lines(out, 1); out.append("\u2022 "); return;
            case "b":
            case "strong": mark = new StyleSpan(BOLD); break;
            case "i":
            case "em": mark = new StyleSpan(ITALIC); break;
            case "a":
                Matcher link = LINK.matcher(attributes);
                if (link.find()) mark = new URLSpan(decoded(link.group(1) != null ? link.group(1) : link.group(2) != null ? link.group(2) : link.group(3)));
                break;
            default: if (isBlock(tag)) lines(out, 2);
        }
        if (mark != null) open.push(new Open(tag, out.length(), mark));
    }
    private static void close(SpannableStringBuilder out, Deque<Open> open, String tag) {
        if (isBlock(tag)) lines(out, 2);
        for (Open each : open) {
            if (!each.tag.equals(tag)) continue;
            open.remove(each);
            if (out.length() > each.start) out.setSpan(each.mark, each.start, out.length(), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            return;
        }
    }
    /** At least so many line ends, but none at the beginning. */
    private static void lines(SpannableStringBuilder out, int count) {
        if (out.length() == 0) return;
        int there = 0;
        while (there < out.length() && out.charAt(out.length() - 1 - there) == '\n') there++;
        for (int i = there; i < count; i++) out.append('\n');
    }

    private static String decoded(String text) {
        Matcher part = Pattern.compile("&(#?[a-zA-Z0-9]+);").matcher(text);
        StringBuffer out = new StringBuffer();
        while (part.find()) part.appendReplacement(out, Matcher.quoteReplacement(character(part.group(1), part.group())));
        return part.appendTail(out).toString();
    }
    private static String character(String name, String unknown) {
        switch (name) {
            case "amp": return "&";
            case "lt": return "<";
            case "gt": return ">";
            case "quot": return "\"";
            case "apos": return "'";
            case "nbsp": return "\u00a0";
            case "copy": return "\u00a9";
            case "mdash": return "\u2014";
            case "ndash": return "\u2013";
            case "hellip": return "\u2026";
            default:
        }
        if (!name.startsWith("#")) return unknown;
        try {
            boolean hexadecimal = name.startsWith("#x") || name.startsWith("#X");
            return new String(Character.toChars(Integer.parseInt(name.substring(hexadecimal ? 2 : 1), hexadecimal ? 16 : 10)));
        } catch (IllegalArgumentException wrong) {
            return unknown;
        }
    }

    public static String escapeHtml(CharSequence text) {
        StringBuilder out = new StringBuilder();
        for (int i = 0; i < text.length(); i++) {
            char c = text.charAt(i);
            if (c == '<') out.append("&lt;");
            else if (c == '>') out.append("&gt;");
            else if (c == '&') out.append("&amp;");
            else if (c > 0x7e || c < ' ') out.append("&#").append((int) c).append(';');
            else out.append(c);
        }
        return out.toString();
    }
}
