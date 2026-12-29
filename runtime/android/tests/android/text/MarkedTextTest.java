package android.text;

import android.text.style.StyleSpan;
import android.text.style.URLSpan;
import ddb.testing.Check;
import java.util.List;

final class MarkedTextTest {
    private static List<Integer> range(Spanned text, Object mark) { return List.of(text.getSpanStart(mark), text.getSpanEnd(mark)); }

    static void marksMoveWithTheText() {
        SpannableStringBuilder text = new SpannableStringBuilder("one two three");
        Object word = new Object(), open = new Object();
        text.setSpan(word, 4, 7, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        text.setSpan(open, 4, 7, Spanned.SPAN_INCLUSIVE_INCLUSIVE);
        text.insert(0, ">>");
        Check.equal(List.of(6, 9), range(text, word));
        text.insert(9, "!");
        text.insert(6, "(");
        Check.equal(List.of(7, 10), range(text, word));
        Check.equal(List.of(6, 11), range(text, open));
        text.delete(0, 8);
        Check.equal("wo! three", text.toString());
        Check.equal(List.of(0, 2), range(text, word));
        text.replace(0, 2, "");
        Check.equal(-1, text.getSpanStart(word));
        text.clear();
        Check.equal(0, text.length());
        text.clearSpans();
        Check.equal(List.of(-1, 0), List.of(text.getSpanEnd(open), text.getSpanFlags(open)));
    }

    static void marksGoIntoCopies() {
        SpannableString text = new SpannableString("abcdef");
        StyleSpan bold = new StyleSpan(1);
        text.setSpan(bold, 1, 4, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        Check.equal(List.of(0, 2), range((Spanned) text.subSequence(2, 6), bold));
        Check.equal(List.of(3, 6), range(new SpannableStringBuilder("xy").append(text), bold));
        Check.equal(List.of(1, 4), range(new SpannedString(text), bold));
        Check.equal(text, new SpannableString("abcdef"));
        text.removeSpan(bold);
        Check.equal(-1, text.getSpanStart(bold));
        Check.fails(IndexOutOfBoundsException.class, "span to 7 of 6", () -> text.setSpan(bold, 0, 7, 0));
        Check.fails(IndexOutOfBoundsException.class, "span from 3 to 2", () -> text.setSpan(bold, 3, 2, 0));
    }

    static void marksAreFound() {
        SpannableString text = new SpannableString("abcdef");
        URLSpan link = new URLSpan("https://a.example");
        text.setSpan(new StyleSpan(1), 0, 2, 0);
        text.setSpan(link, 2, 4, 0);
        Check.equal(new URLSpan[] {link}, text.getSpans(0, 6, URLSpan.class));
        Check.equal(0, text.getSpans(0, 2, URLSpan.class).length);
        Check.equal(2, text.getSpans(0, 6, Object.class).length);
        Check.equal(List.of(2, 4, 6), List.of(text.nextSpanTransition(0, 6, null), text.nextSpanTransition(2, 6, null), text.nextSpanTransition(4, 6, null)));
    }

    static void filtersChangeWhatIsTyped() {
        SpannableStringBuilder text = new SpannableStringBuilder();
        text.setFilters(new InputFilter[] {new InputFilter.AllCaps(), new InputFilter.LengthFilter(4)});
        text.append("abc").append("def");
        Check.equal("ABCD", text.toString());
        text.append('x');
        Check.equal("ABCD", text.toString());
        text.replace(0, 2, "z");
        Check.equal("ZCD", text.toString());
    }

    static void htmlBecomesText() {
        Spanned text = Html.fromHtml("<!-- no --><p>Hello   <b>big</b>\n world&nbsp;&amp; &#65;&#x42;&none; &#xffffffff;</p><ul><li>one<li>two</ul>a<br>b <i>c</i>< d");
        Check.equal("Hello big world\u00a0& AB&none; &#xffffffff;\n\n\u2022 one\n\u2022 two\n\na\nb c< d", text.toString());
        StyleSpan[] styles = text.getSpans(0, text.length(), StyleSpan.class);
        Check.equal(List.of(2, 1, 2), List.of(styles.length, styles[0].getStyle(), styles[1].getStyle()));
        Check.equal(List.of(6, 9), range(text, styles[0]));
        Check.equal("&lt;a&gt; &amp; &#228;", Html.escapeHtml("<a> & \u00e4"));
    }
    static void linksAreKept() {
        Spanned text = Html.fromHtml("<a href=\"https://a.example/?a=1&amp;b=2\">x</a> <A HREF='b'>y</A> <a href=c>z</a> <a name=d>w</a></b>");
        URLSpan[] links = text.getSpans(0, text.length(), URLSpan.class);
        Check.equal(List.of("https://a.example/?a=1&b=2", "b", "c"), java.util.Arrays.stream(links).map(URLSpan::getURL).toList());
        Check.equal("x y z w", text.toString());
    }
}
