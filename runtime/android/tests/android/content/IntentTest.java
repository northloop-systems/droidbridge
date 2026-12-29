package android.content;

import android.net.Uri;
import ddb.testing.Check;
import java.util.List;

final class IntentTest {
    static void dataAndTypeAreSetTogether() {
        Uri page = Uri.parse("https://a.example");
        Intent intent = new Intent("a", page).setPackage("p");
        Check.equal(List.of("https", "https://a.example"), List.of(intent.getScheme(), intent.getDataString()));
        intent.setType("text/plain");
        Check.equal(null, intent.getData());
        intent.setData(page);
        Check.equal(null, intent.getType());
        intent.setDataAndType(page, "text/html").setFlags(3).removeFlags(1);
        Intent copy = new Intent(intent.putExtra("k", 5));
        intent.removeExtra("k");
        Check.equal(List.of("a", page, "text/html", "p", 2, 5), List.of(copy.getAction(), copy.getData(), copy.getType(), copy.getPackage(), copy.getFlags(), copy.getIntExtra("k", 0)));
        Check.that(intent.getExtras() == null && !intent.hasExtra("k"), "the copy has its own");
        Check.equal(5, intent.putExtras(copy).getExtras().getInt("k"));
        Check.that(!intent.replaceExtras(null).hasExtra("k"), "all are gone");
    }
    static void extrasHaveTheirTypes() {
        Intent intent = new Intent().putExtra("b", true).putExtra("l", 5L).putExtra("f", 1.5f).putExtra("d", 2.5).putExtra("s", new String[] {"x"}).putExtra("i", new int[] {1}).putExtra("y", new byte[] {2});
        Check.equal(List.of(true, 5L, 1.5f, 2.5), List.of(intent.getBooleanExtra("b", false), intent.getLongExtra("l", 0), intent.getFloatExtra("f", 0), intent.getDoubleExtra("d", 0)));
        Check.equal(new String[] {"x"}, intent.getStringArrayExtra("s"));
        Check.equal(new int[] {1}, intent.getIntArrayExtra("i"));
        Check.equal(new byte[] {2}, intent.getByteArrayExtra("y"));
        Check.equal(9L, intent.getLongExtra("none", 9));
    }
    static void filtersWantAll() {
        IntentFilter filter = new IntentFilter("a");
        filter.addAction("a");
        filter.addAction("b");
        Check.equal(List.of(2, "b"), List.of(filter.countActions(), filter.getAction(1)));
        Check.that(filter.ddbMatches(new Intent("b")) && !filter.ddbMatches(new Intent("c")) && !filter.ddbMatches(new Intent()), "one of the actions");
        Check.that(!filter.ddbMatches(new Intent("a").addCategory("c")), "all of the categories");
        Check.that(!filter.ddbMatches(new Intent("a", Uri.parse("x:y"))), "no data unless it is wanted");
        filter.addCategory("c");
        filter.addDataScheme("x");
        filter.setPriority(5);
        IntentFilter copy = new IntentFilter(filter);
        Check.that(copy.ddbMatches(new Intent("a", Uri.parse("x:y")).addCategory("c")) && !copy.ddbMatches(new Intent("a")) && copy.getPriority() == 5, "a copy wants the same");
        Check.fails(UnsupportedOperationException.class, "", () -> { copy.actionsIterator().next(); copy.actionsIterator().remove(); });
        Check.fails(NullPointerException.class, "", () -> copy.addAction(null));
    }
}
