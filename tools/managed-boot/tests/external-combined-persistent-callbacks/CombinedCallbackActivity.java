package dev.ddb.external;

public final class CombinedCallbackActivity extends CombinedPersistentActivity {
    private final CallbackBridge first = new CallbackBridge(0);
    private final CallbackBridge second = new CallbackBridge(17);
    @Override protected void onRendered(int index, int color) {
        int expected = (color ^ first.readState()) + 1;
        int actual = first.round(color);
        if (actual != expected || first.readState() != expected) {
            System.err.println("DDB authored callback state mismatch: expected=" + expected + " actual=" + actual + " state=" + first.readState());
            throw new AssertionError("real Java callback state");
        }
        int value = index % 2 == 0 ? Integer.MIN_VALUE : Integer.MAX_VALUE;
        int next = (value ^ second.readState()) + 1;
        if (second.round(value) != next || second.readState() != next || first.readState() != expected)
            throw new AssertionError("callback receiver identity and signed extrema");
        if (index != 1) return;
        String mode = getApplicationInfo().metaData.getString("surface-mode");
        int reject = 0;
        switch (mode) {
            case "callback-unknown": reject=1; break;
            case "callback-static": reject=2; break;
            case "callback-descriptor": reject=3; break;
            case "callback-stale-class": reject=4; break;
            case "callback-stale-method": reject=5; break;
            case "callback-exception": reject=6; break;
            case "callback-reenter": reject=7; break;
            case "callback-private": reject=8; break;
            case "callback-inherited": reject=9; break;
            case "callback-wrong-receiver": reject=10; break;
            default: break;
        }
        if (reject != 0) {
            first.refuse(reject);
            throw new AssertionError("unsupported callback accepted");
        }
        System.err.println("DDB authored live services app callback verified");
    }
}
