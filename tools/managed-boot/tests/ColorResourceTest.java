package ddb.runtime;

import android.content.res.Resources;

/** Malformed and nonlocal report controls, independent of signed-path positive proof. */
public final class ColorResourceTest {
    private static void absent(Resources r,int id) {
        try { r.getColor(id); throw new AssertionError("unsupported color accepted: " + id); }
        catch (Resources.NotFoundException expected) { }
    }
    public static void main(String[] args) {
        String report="Binary APK\nPackage name=dev.fixture id=7f\n"
                +"    resource 0x7f010001 color/solid\n      () #ff123456\n"
                +"    resource 0x7f010002 color/alias\n      () @0x7f010001\n"
                +"    resource 0x7f010003 color/malformed\n      () #123456789\n"
                +"    resource 0x7f010004 color/bad_digit\n      () #ff12GG56\n"
                +"    resource 0x7f010005 color/short\n      () #123456\n"
                +"    resource 0x7f010006 color/cross\n      () @integer/number\n"
                +"    resource 0x7f010007 color/cycle_a\n      () @color/cycle_b\n"
                +"    resource 0x7f010008 color/cycle_b\n      () @color/cycle_a\n"
                +"    resource 0x7f010009 color/foreign\n      () @0x01010000\n"
                +"    resource 0x7f020001 integer/number\n      () 42\n"
                +"Package name=android id=01\n    resource 0x01010000 color/foreign\n      () #ff000000\n";
        Resources r=LocalResources.fromReport("dev.fixture",report);
        if (r.getColor(0x7f010001)!=0xff123456 || r.getColor(0x7f010002)!=0xff123456 || r.getInteger(0x7f020001)!=42)
            throw new AssertionError("valid ARGB/alias or independent integer");
        for (int id=0x7f010003;id<=0x7f010009;id++) absent(r,id);
        absent(r,0x01010000); absent(r,0x7f020001);
        try { LocalResources.fromReport("dev.fixture",report+"Package name=dev.fixture id=7f\n"); throw new AssertionError("duplicate report accepted"); }
        catch (IllegalArgumentException expected) { }
        System.out.println("Color report valid ARGB, numeric aliases, malformed, cross-type, cycle, foreign and duplicate controls verified");
    }
}
