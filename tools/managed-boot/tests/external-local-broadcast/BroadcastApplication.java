package org.northloop.external;

import android.app.Application;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.os.Handler;
import android.os.Looper;
import java.util.ArrayList;
import java.util.List;

@SuppressWarnings("deprecation")
public final class BroadcastApplication extends Application {
    static final String ACTION="org.northloop.external.LOCAL_EVENT", OTHER="org.northloop.external.OTHER", LATE="org.northloop.external.LATE";
    String mode;
    int a,b,c,activity,late;
    final BroadcastReceiver first=new BroadcastReceiver() {
        @Override public void onReceive(Context context,Intent intent) {
            verify(context,intent); a++;
            require(intent.getIntExtra("value",0)==a,"intent sender/receiver copy");
            intent.putExtra("value",999);
            if (a==1) {
                // Re-register same object: the previous recipient identity is retired.
                unregisterReceiver(canceled);
                registerReceiver(canceled,new IntentFilter(ACTION),RECEIVER_NOT_EXPORTED);
            }
            if ("callback-error".equals(mode)) throw new IllegalStateException("authored broadcast callback failure");
        }
    };
    final BroadcastReceiver second=new BroadcastReceiver() {
        @Override public void onReceive(Context context,Intent intent) {
            verify(context,intent); b++;
            require(intent.getIntExtra("value",0)==b,"receiver mutated another receiver's copy");
        }
    };
    final BroadcastReceiver canceled=new BroadcastReceiver() {
        @Override public void onReceive(Context context,Intent intent) {
            verify(context,intent); c++;
            require(intent.getIntExtra("value",0)==2,"canceled delivery escaped registration generation");
        }
    };
    final BroadcastReceiver lateReceiver=new BroadcastReceiver() {
        @Override public void onReceive(Context context,Intent intent) {
            require(context==BroadcastApplication.this && Looper.myLooper()==Looper.getMainLooper() && LATE.equals(intent.getAction()),"late owner/action");
            late++; require(a==2 && b==2 && c==1 && activity==1 && late==1,"wrong live recipient counts");
            if ("late-error".equals(mode)) throw new IllegalStateException("authored late broadcast callback failure");
            System.err.println("DDB authored application receiver delivered after Activity retirement");
        }
    };
    static void require(boolean yes,String message) { if (!yes) throw new AssertionError(message); }
    private void verify(Context context,Intent intent) {
        require(context==this && Looper.myLooper()==Looper.getMainLooper() && ACTION.equals(intent.getAction()),"wrong receiver owner/thread/action");
    }
    Intent event(String action,int value) { return new Intent(action).setPackage(getPackageName()).putExtra("value",value); }
    static void refused(Runnable work) {
        try { work.run(); throw new AssertionError("unsupported broadcast accepted"); }
        catch (IllegalArgumentException | UnsupportedOperationException expected) { }
    }
    static BroadcastReceiver unexpected() { return new BroadcastReceiver() {
        @Override public void onReceive(Context context,Intent intent) { throw new AssertionError("unexpected broadcast received"); }
    }; }
    @Override public void onCreate() {
        mode=getApplicationInfo().metaData.getString("broadcast-mode","normal");
        if ("churn-error".equals(mode)) {
            registerReceiver(new BroadcastReceiver() {
                private int deliveries;
                @Override public void onReceive(Context context, Intent intent) {
                    require(context==BroadcastApplication.this && Looper.myLooper()==Looper.getMainLooper(),"churn owner");
                    deliveries++;
                    require(deliveries<=128,"churn escaped 128-delivery drain limit");
                    if (deliveries==128) System.err.println("DDB authored churn 128th delivery observed");
                    sendBroadcast(event(OTHER,deliveries));
                }
            },new IntentFilter(OTHER),RECEIVER_NOT_EXPORTED);
            sendBroadcast(event(OTHER,0));
            return;
        }
        IntentFilter mutable=new IntentFilter(ACTION);
        require(mutable.countActions()==1 && ACTION.equals(mutable.getAction(0)) && mutable.hasAction(ACTION),"filter actions");
        require(registerReceiver(first,mutable,RECEIVER_NOT_EXPORTED)==null,"fabricated sticky result");
        mutable.addAction(OTHER);
        registerReceiver(second,new IntentFilter(ACTION),RECEIVER_NOT_EXPORTED);
        registerReceiver(canceled,new IntentFilter(ACTION),RECEIVER_NOT_EXPORTED);
        registerReceiver(lateReceiver,new IntentFilter(LATE),RECEIVER_NOT_EXPORTED);
        refused(() -> registerReceiver(first,new IntentFilter(ACTION),RECEIVER_NOT_EXPORTED));
        refused(() -> registerReceiver(null,new IntentFilter(ACTION),RECEIVER_NOT_EXPORTED));
        refused(() -> registerReceiver(first,new IntentFilter(ACTION),RECEIVER_EXPORTED));
        refused(() -> registerReceiver(first,new IntentFilter(ACTION)));
        refused(() -> registerReceiver(first,new IntentFilter(ACTION),"org.northloop.external.PERMISSION",null,RECEIVER_NOT_EXPORTED));
        refused(() -> registerReceiver(first,new IntentFilter(ACTION),null,new Handler(Looper.getMainLooper()),RECEIVER_NOT_EXPORTED));
        refused(() -> registerReceiver(first,new IntentFilter("android.intent.action.BOOT_COMPLETED"),RECEIVER_NOT_EXPORTED));
        refused(() -> new IntentFilter(ACTION).addCategory("category"));
        refused(() -> sendBroadcast(event(ACTION,1).setPackage("other.application")));
        refused(() -> sendBroadcast(new Intent(ACTION)));
        refused(() -> sendBroadcast(event(ACTION,1).setType("text/plain")));
        refused(() -> sendBroadcast(event(ACTION,1).putExtra("long",new String(new char[4097]))));
        Intent tooMany=event(ACTION,1);
        for (int i=0;i<128;i++) tooMany.putExtra("key"+i,i);
        refused(() -> sendBroadcast(tooMany));
        Intent aggregate=new Intent(OTHER).setPackage(getPackageName());
        String text=new String(new char[4095]);
        for (char key='a';key<='p';key++) aggregate.putExtra(String.valueOf(key),text);
        sendBroadcast(aggregate); // 16 * (1 + 4095) == exactly 65536; no matching recipient
        aggregate.putExtra("a",new String(new char[4096]));
        try { sendBroadcast(aggregate); throw new AssertionError("aggregate budget accepted 65537 characters"); }
        catch (IllegalArgumentException expected) { require(expected.getMessage().contains("character limit"),"wrong aggregate refusal"); }
        System.err.println("DDB authored exact extras aggregate boundary 65536/65537 verified");
        List<BroadcastReceiver> extras=new ArrayList<>();
        for (int i=0;i<28;i++) {
            BroadcastReceiver r=unexpected(); extras.add(r); registerReceiver(r,new IntentFilter(OTHER),RECEIVER_NOT_EXPORTED);
        }
        try { registerReceiver(unexpected(),new IntentFilter(OTHER),RECEIVER_NOT_EXPORTED); throw new AssertionError("receiver limit accepted"); }
        catch (IllegalStateException expected) { }
        for (BroadcastReceiver r : extras) unregisterReceiver(r);
        refused(() -> sendBroadcast(event(ACTION,1),"org.northloop.external.PERMISSION"));
        refused(() -> sendStickyBroadcast(event(ACTION,1)));
        refused(() -> sendOrderedBroadcast(event(ACTION,1),null));
        Intent contradictory = new Intent(ACTION) { @Override public String getPackage() { return BroadcastApplication.this.getPackageName(); } }.setPackage("other.application");
        refused(() -> sendBroadcast(contradictory));
        Throwable[] failure={null}; Thread worker=new Thread(() -> { try { sendBroadcast(event(ACTION,1)); } catch (Throwable t) { failure[0]=t; } });
        worker.start(); try { worker.join(); } catch (InterruptedException e) { throw new AssertionError(e); }
        require(failure[0] instanceof IllegalStateException,"worker dispatch accepted");
        if ("exported-error".equals(mode)) registerReceiver(first,new IntentFilter(ACTION),RECEIVER_EXPORTED);
        if ("system-error".equals(mode)) sendBroadcast(event("android.intent.action.BOOT_COMPLETED",0));
        sendBroadcast(event(OTHER,1)); // registration copied before filter mutation; no matches
        Intent initial=event(ACTION,1); sendBroadcast(initial); initial.putExtra("value",999);
        require(a==0 && b==0 && c==0,"callback delivered inline");
    }
}
