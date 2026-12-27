package org.northloop.external;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.Resources;
import android.graphics.Canvas;
import android.net.Uri;
import android.os.Bundle;
import android.view.View;

public final class ExternalActivity extends Activity {
    private static void check(boolean ok, String message) { if (!ok) throw new AssertionError(message); }
    private static void missing(Runnable read) {
        try { read.run(); throw new AssertionError("expected missing resource"); }
        catch (Resources.NotFoundException expected) { }
    }
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        String mode;
        try { mode=getPackageManager().getApplicationInfo(getPackageName(),PackageManager.GET_META_DATA).metaData.getString("intent-color-mode"); }
        catch (PackageManager.NameNotFoundException e) { throw new AssertionError(e); }
        System.err.println("authored intent/color mode " + mode);
        check(getIntent().getData()==null && getIntent().getExtras()==null, "launcher has no synthetic data");
        String raw="demo://example.test:123/object%20name?q=a%2Bb#part";
        Uri uri=Uri.parse(raw);
        check(uri.toString().equals(raw) && uri.getScheme().equals("demo") && uri.getHost().equals("example.test") && uri.getPort()==123, "URI identity");
        check(uri.getPath().equals("/object name") && uri.getEncodedPath().equals("/object%20name") && uri.getQuery().equals("q=a+b") && uri.getFragment().equals("part"), "URI components");
        check(uri.equals(Uri.parse(raw)) && uri.hashCode()==Uri.parse(raw).hashCode() && !uri.equals(Uri.parse(raw.toUpperCase(java.util.Locale.ROOT))), "encoded URI equality");
        check(Uri.parse("local:opaque").isOpaque() && Uri.parse("relative/path").isRelative(),"URI forms");
        try { Uri.parse("demo://example.test/%GG"); throw new AssertionError("invalid URI admitted"); }
        catch (IllegalArgumentException expected) { }
        Intent i=new Intent("fixture.action",uri);
        check(i.getData()==uri && i.getDataString().equals(raw) && i.getScheme().equals("demo"),"intent data");
        check(i.setType("text/plain")==i && i.getData()==null && i.getType().equals("text/plain"),"setType clears data");
        i.setData(uri); check(i.getType()==null,"setData clears type");
        i.setDataAndType(uri,"text/plain");
        i.putExtra("string","value").putExtra("null",(String)null).putExtra("boolean",true).putExtra("byte",(byte)-8)
                .putExtra("short",(short)300).putExtra("char",'Q').putExtra("int",1234).putExtra("long",9876543210L)
                .putExtra("float",1.25f).putExtra("double",2.5d);
        check(i.getStringExtra("string").equals("value") && i.hasExtra("null") && i.getStringExtra("null")==null,"string/null extras");
        check(i.getBooleanExtra("boolean",false) && i.getByteExtra("byte",(byte)0)==-8 && i.getShortExtra("short",(short)0)==300 && i.getCharExtra("char",'X')=='Q',"small extras");
        check(i.getIntExtra("int",0)==1234 && i.getLongExtra("long",0)==9876543210L && i.getFloatExtra("float",0)==1.25f && i.getDoubleExtra("double",0)==2.5d,"numeric extras");
        check(i.getIntExtra("long",-99)==-99 && i.getLongExtra("missing",-77)==-77 && i.getStringExtra("int")==null,"exact type defaults");
        Bundle copy=i.getExtras(); copy.putString("string","changed"); check(i.getStringExtra("string").equals("value"),"extras snapshot");
        Intent clone=new Intent(i); clone.removeExtra("string"); check(i.hasExtra("string") && !clone.hasExtra("string") && clone.getData()==uri && clone.getType().equals("text/plain"),"intent copy isolation");
        clone.replaceExtras(copy); copy.remove("string"); check(clone.getStringExtra("string").equals("changed"),"replace snapshot");
        clone.replaceExtras((Bundle)null); check(clone.getExtras()==null,"remove all");
        Bundle one=new Bundle(); one.putInt("one",1); clone.putExtras(one); one.putInt("one",2); check(clone.getIntExtra("one",0)==1,"merge snapshot"); clone.removeExtra("one"); check(clone.getExtras()==null,"last removal");
        Resources r=getResources();
        int color=r.getIdentifier("swatch","color",getPackageName());
        int alias=r.getIdentifier("alias","color",getPackageName());
        int alpha=r.getIdentifier("alpha","color",getPackageName());
        int shortRgb=r.getIdentifier("short_rgb","color",getPackageName());
        int number=r.getIdentifier("number","integer",getPackageName());
        int night=r.getIdentifier("night_only","color",getPackageName());
        check(r.getColor(color)==0xff112233 && r.getColor(alias,null)==r.getColor(color) && r.getColor(alpha)==0x80445566 && r.getColor(shortRgb)==0xffaabbcc,"actual resource ARGB");
        check(r.getInteger(number)==42 && r.getResourceTypeName(alias).equals("color"), "integer/color type separation");
        missing(() -> r.getColor(0)); missing(() -> r.getColor(number)); missing(() -> r.getInteger(color)); missing(() -> r.getColor(night));
        if ("unknown".equals(mode)) r.getColor(0);
        if ("wrong-type".equals(mode)) r.getColor(number);
        if ("qualifier".equals(mode)) r.getColor(night);
        if ("malformed-uri".equals(mode)) Uri.parse("demo://bad/%GG");
        setContentView(new View(this) { @Override protected void onDraw(Canvas canvas) { canvas.drawColor(r.getColor(alias)); } });
        System.err.println("DDB authored Intent data/extras and resource colors verified");
    }
}
