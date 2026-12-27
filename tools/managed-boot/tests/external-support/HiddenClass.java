package android.support.ddbfixture;
public final class HiddenClass {
    static { System.setProperty("ddb.support.fixture.initialized", "true"); }
}
