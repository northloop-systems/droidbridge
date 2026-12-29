package android.content.res;

import android.util.TypedValue;
import ddb.runtime.BinaryXml;
import ddb.testing.Check;
import java.util.List;
import java.util.Map;

import static ddb.runtime.XmlFile.element;

final class TypedArrayTest {
    private static final int TEXT = 0x7f010001, NUMBER = 0x7f020001;
    private static final int[] ALL = {1, 2, 3, 4, 5, 6, 7, 8, 9, 10};

    static void hasWhatTheViewSays() {
        Resources resources = new Resources("a", Map.of(TEXT, new Resources.Entry("string", "a", "text"), NUMBER, new Resources.Entry("integer", "a", 5)));
        BinaryXml xml = new BinaryXml(element("a").with(1, "own").with(2, TypedValue.TYPE_REFERENCE, TEXT).with(3, TypedValue.TYPE_REFERENCE, NUMBER).with(4, TypedValue.TYPE_INT_BOOLEAN, -1)
                .with(5, TypedValue.TYPE_DIMENSION, 0x4000 | 0 << 4).with(6, TypedValue.TYPE_FLOAT, Float.floatToIntBits(2.5f)).with(7, TypedValue.TYPE_ATTRIBUTE, 9)
                .with(8, TypedValue.TYPE_DIMENSION, 0x00000110).with(9, TypedValue.TYPE_FRACTION, 0x40000031).bytes());
        xml.next();
        try (TypedArray array = resources.obtainAttributes(xml, ALL)) {
            Check.equal(List.of(10, 8, 7), List.of(array.length(), array.getIndexCount(), array.getIndex(6)));
            Check.equal(List.of("own", "own", "text"), List.of(array.getString(0), array.getNonResourceString(0), array.getText(1)));
            Check.equal(null, array.getNonResourceString(1));
            Check.equal(List.of(5, 5, TEXT, 9), List.of(array.getInt(2, 9), array.getInteger(2, 9), array.getResourceId(1, 9), array.getResourceId(0, 9)));
            Check.equal(List.of(true, 64f, 64, 64, 2.5f), List.of(array.getBoolean(3, false), array.getDimension(4, 1), array.getDimensionPixelSize(4, 1), array.getLayoutDimension(4, 1), array.getFloat(5, 1)));
            Check.equal(1, array.getDimensionPixelSize(7, 9));
            Check.equal(50f, array.getFraction(8, 7, 100, 1));
            Check.that(!array.hasValue(6) && !array.hasValue(9), "what only a theme says is unset");
            Check.equal(List.of(9, 9f, 9), List.of(array.getInt(9, 9), array.getFloat(9, 9), array.getColor(9, 9)));
            Check.fails(UnsupportedOperationException.class, "type 3", () -> array.getInteger(0, 1));
            Check.fails(UnsupportedOperationException.class, "supply a layout_width", () -> array.getLayoutDimension(9, "layout_width"));
            Check.fails(ArrayIndexOutOfBoundsException.class, "8", () -> array.getIndex(8));
            TypedValue out = new TypedValue();
            Check.that(array.getValue(5, out) && out.getFloat() == 2.5f && !array.getValue(9, out), "a copy");
        }
    }

    static void numbersHaveUnits() {
        android.util.DisplayMetrics metrics = new android.util.DisplayMetrics();
        metrics.density = 2;
        metrics.scaledDensity = 3;
        metrics.xdpi = 254;
        float[] expected = {10, 20, 30, 2540 / 72f, 2540, 100, 0};
        for (int unit = 0; unit < expected.length; unit++) Check.that(Math.abs(expected[unit] - TypedValue.applyDimension(unit, 10, metrics)) < 0.001, "unit " + unit);
        Check.equal(-1f, TypedValue.complexToFloat(0xffffff00));
        Check.equal(0.5f, TypedValue.complexToFloat(0x40000030));
    }
}
