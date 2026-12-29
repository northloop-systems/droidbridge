package android.os;

/** There is one person, who is at the computer. */
public class UserManager {
    UserManager() { }

    public boolean isUserUnlocked() { return true; }
    public boolean isUserAGoat() { return false; }
    public boolean isSystemUser() { return true; }
    public boolean isManagedProfile() { return false; }
}
