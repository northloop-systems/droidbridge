#!/usr/bin/python3 -I
"""Google sign-in for Android games that ask Google Play Games for an ID token.

  google_signin.py login             sign in once, on Google's own page
  google_signin.py login --code-file FILE
                                    the same with your own browser: sign in at
                                    accounts.google.com/EmbeddedSetup and put the
                                    value of its oauth_token cookie in FILE
  google_signin.py mint OUT ...      write short-lived credentials for one app
  google_signin.py logout            forget the saved account

Google Play Services does this on a phone. The protocol follows microG. `login`
saves a token with broad access to the account in a file only this user can
read. Games never see it: `mint` gives them only the ID token they asked for.
"""
import argparse, base64, json, os, secrets, sys, tempfile, time
import urllib.error, urllib.parse, urllib.request

AUTH = "https://android.clients.google.com/auth"
SETUP = "https://accounts.google.com/EmbeddedSetup"
GMS = "com.google.android.gms"
GMS_SIGNATURE = "38918a453d07199354f8b19af05ec6562ced5788"
GMS_VERSION = "240913000"
STORE = os.path.join(os.environ.get("XDG_CONFIG_HOME") or os.path.expanduser("~/.config"), "droidbridge", "google.json")


class AuthError(Exception):
    pass


def save(path, text):
    """Replace a private file in one step."""
    folder = os.path.dirname(os.path.abspath(path))
    os.makedirs(folder, mode=0o700, exist_ok=True)
    handle, partial = tempfile.mkstemp(dir=folder)  # Created with mode 0600.
    with os.fdopen(handle, "w") as out:
        out.write(text)
    os.replace(partial, path)


def auth(**fields):
    fields = {"accountType": "HOSTED_OR_GOOGLE", "source": "android", "device_country": "us", "operatorCountry": "us",
              "lang": "en_US", "sdk_version": "34", "google_play_services_version": GMS_VERSION, **fields}
    request = urllib.request.Request(AUTH, urllib.parse.urlencode(fields).encode(),
                                     {"User-Agent": "GoogleAuth/1.4", "app": fields["app"], "device": fields["androidId"]})
    try:
        with urllib.request.urlopen(request, timeout=20) as reply:
            text = reply.read().decode()
    except urllib.error.HTTPError as error:
        text = error.read().decode(errors="replace")
    answer = dict(line.split("=", 1) for line in text.splitlines() if "=" in line)
    if "Error" in answer:
        raise AuthError(answer["Error"] + (" (" + answer["Info"] + ")" if "Info" in answer else ""))
    return answer


def exchange(cookie):
    """Trade the page's single-use code for the account token."""
    android_id = secrets.token_hex(8)
    answer = auth(androidId=android_id, app=GMS, client_sig=GMS_SIGNATURE, callerPkg=GMS, callerSig=GMS_SIGNATURE,
                  service="ac2dm", Token=cookie, ACCESS_TOKEN="1", add_account="1", get_accountid="1", has_permission="1",
                  droidguard_results="null")
    if not answer.get("Token") or not answer.get("Email"):
        raise AuthError("Google sent no account token; it returned " + ", ".join(sorted(answer)))
    save(STORE, json.dumps({"email": answer["Email"], "token": answer["Token"], "android_id": android_id}))


def login():
    import gi
    gi.require_version("Gtk", "3.0")
    gi.require_version("WebKit2", "4.1")
    from gi.repository import GLib, Gtk, WebKit2
    outcome = []
    context = WebKit2.WebContext.new_ephemeral()  # Nothing from this page is kept.
    cookies = context.get_cookie_manager()
    cookies.set_accept_policy(WebKit2.CookieAcceptPolicy.ALWAYS)
    view = WebKit2.WebView.new_with_context(context)
    view.get_settings().set_hardware_acceleration_policy(WebKit2.HardwareAccelerationPolicy.NEVER)
    window = Gtk.Window(title="Sign in to Google for Among Us")
    window.set_default_size(520, 760)
    address = Gtk.Label(margin=6, selectable=True, ellipsize=3)
    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    box.pack_start(address, False, False, 0)
    box.pack_start(view, True, True, 0)
    window.add(box)

    def host(*_):
        parts = urllib.parse.urlsplit(view.get_uri() or "")
        address.set_text(parts.scheme + "://" + parts.netloc)

    def found(manager, result):
        try:
            jar = manager.get_cookies_finish(result)
        except GLib.Error:
            return
        for cookie in jar:
            if cookie.get_name() == "oauth_token" and cookie.get_value() and not outcome:
                outcome.append(cookie.get_value())
                window.destroy()

    def poll():
        if outcome:
            return False
        cookies.get_cookies("https://accounts.google.com/", None, found)
        return True

    view.connect("notify::uri", host)
    window.connect("destroy", Gtk.main_quit)
    GLib.timeout_add(500, poll)
    view.load_uri(SETUP)
    window.show_all()
    Gtk.main()
    if not outcome:
        sys.exit("The window was closed before sign-in finished.")
    exchange(outcome[0])
    print("Signed in.")


def player(access):
    request = urllib.request.Request("https://www.googleapis.com/games/v1/players/me", headers={"Authorization": "OAuth " + access})
    try:
        with urllib.request.urlopen(request, timeout=20) as reply:
            return json.load(reply)
    except urllib.error.HTTPError as error:
        print(f"No Play Games profile was available (HTTP {error.code}).", file=sys.stderr)
        return {}


def mint(options):
    with open(STORE) as saved:
        account = json.load(saved)
    common = dict(androidId=account["android_id"], app=options.package, client_sig=options.signature, callerPkg=GMS,
                  callerSig=GMS_SIGNATURE, is_called_from_account_manager="1", Email=account["email"], Token=account["token"],
                  has_permission="1")
    games = auth(service="oauth2:https://www.googleapis.com/auth/games_lite", include_granted_scopes="1", **common)
    if "Auth" not in games:
        raise AuthError("Google wants consent for Play Games: " + games.get("issueAdvice", "unknown"))
    identity = auth(service="audience:server:client_id:" + options.client_id, oauth2_include_email="1",
                    oauth2_include_profile="0", include_granted_scopes="0", **common)
    token = identity.get("Auth", "")
    if token.count(".") != 2:
        raise AuthError("Google sent no ID token: " + identity.get("issueAdvice", "unknown"))
    claims = token.split(".")[1]
    claims = json.loads(base64.urlsafe_b64decode(claims + "=" * (-len(claims) % 4)))
    if claims.get("aud") != options.client_id:
        raise AuthError("the ID token is for another client")
    me = player(games["Auth"])
    values = {"id_token": token, "email": account["email"], "player_id": me.get("playerId", ""),
              "display_name": me.get("displayName", ""), "icon": me.get("avatarImageUrl", "")}
    save(options.out, "".join(f"{k}={' '.join(str(v).split())}\n" for k, v in values.items()))
    print(f"ID token ready; valid for {max(0, int(claims['exp'] - time.time())) // 60} minutes.")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    logins = commands.add_parser("login")
    logins.add_argument("--code-file")
    commands.add_parser("logout")
    commands.add_parser("status")
    mints = commands.add_parser("mint")
    mints.add_argument("out")
    mints.add_argument("--package", required=True)
    mints.add_argument("--signature", required=True, help="SHA-1 of the app's signing certificate")
    mints.add_argument("--client-id", required=True)
    options = parser.parse_args()
    try:
        if options.command == "login" and options.code_file:
            with open(options.code_file) as code:
                exchange(code.read().strip())
            print("Signed in.")
        elif options.command == "login":
            login()
        elif options.command == "logout":
            if os.path.exists(STORE):
                os.remove(STORE)
            print("Forgotten here. Remove the device at https://myaccount.google.com/device-activity too.")
        elif options.command == "status":
            sys.exit(0 if os.path.exists(STORE) else 1)
        else:
            mint(options)
    except (AuthError, OSError, ValueError, KeyError) as error:
        sys.exit(f"Google sign-in failed: {error}")


if __name__ == "__main__":
    main()
