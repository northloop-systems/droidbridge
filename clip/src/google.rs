//! Google sign-in for the game, which asks Google Play Games for an ID token.
//! Google Play Services does this on a phone; the protocol follows microG. The
//! account token has broad access and stays in a file only this user can read.
//! The game gets only the ID token it asks for.
use crate::{audio::config, convert::PACKAGE, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use std::{collections::BTreeMap, ffi::{c_char, c_int, c_uint, c_void, CStr}, fs, io::{Read, Write}, os::unix::fs::OpenOptionsExt, path::{Path, PathBuf}, process::Command, ptr, time::Duration};

const GMS: &str = "com.google.android.gms";
const GMS_SIGNATURE: &str = "38918a453d07199354f8b19af05ec6562ced5788";
/// Among Us's own signature and client, which it would use on a phone too.
const SIGNATURE: &str = "4f68482d82a8a932da61b30721310e5dfa0976fa";
const CLIENT: &str = "229679017402-kjalm0imngijq5q4vhesmsvqqgm2h5t7.apps.googleusercontent.com";

fn store() -> PathBuf { config().join("google.json") }
pub fn saved() -> bool { store().exists() }
pub fn forget() -> Result<()> { if saved() { fs::remove_file(store())?; } Ok(()) }

/// Replace a private file in one step.
fn save(path: &Path, text: &str) -> Result<()> {
    crate::private_dir(path.parent().ok_or("no folder")?)?;
    let new = path.with_extension("new");
    let _ = fs::remove_file(&new);
    fs::OpenOptions::new().create_new(true).write(true).mode(0o600).open(&new)?.write_all(text.as_bytes())?;
    fs::rename(new, path)?;
    Ok(())
}

fn auth(fields: &[(&str, &str)]) -> Result<BTreeMap<String, String>> {
    let mut form = vec![("accountType", "HOSTED_OR_GOOGLE"), ("source", "android"), ("device_country", "us"), ("operatorCountry", "us"), ("lang", "en_US"),
        ("sdk_version", "34"), ("google_play_services_version", "240913000"), ("has_permission", "1"), ("callerPkg", GMS), ("callerSig", GMS_SIGNATURE)];
    form.extend(fields);
    let field = |name: &str| fields.iter().find(|f| f.0 == name).map_or("", |f| f.1);
    let reply = ureq::post("https://android.clients.google.com/auth").timeout(Duration::from_secs(20))
        .set("User-Agent", "GoogleAuth/1.4").set("app", field("app")).set("device", field("androidId")).send_form(&form);
    let text = match reply { Ok(reply) | Err(ureq::Error::Status(_, reply)) => reply.into_string()?, Err(error) => return Err(error.into()) };
    let answer: BTreeMap<String, String> = text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect();
    match answer.get("Error") { Some(error) => Err(format!("Google says {error}").into()), None => Ok(answer) }
}

/// Open Google's own page, and trade its single-use code for the account token.
pub fn login() -> Result<()> {
    let window = Command::new(std::env::current_exe()?).arg("__google-window").output()?;
    let code = String::from_utf8(window.stdout)?;
    if code.is_empty() {
        let reason = String::from_utf8_lossy(&window.stderr);
        return Err(reason.lines().last().filter(|_| !window.status.success()).unwrap_or("the window was closed").into());
    }
    let mut random = [0; 8];
    fs::File::open("/dev/urandom")?.read_exact(&mut random)?;
    let device = crate::hex(&random);
    let answer = auth(&[("androidId", &device), ("app", GMS), ("client_sig", GMS_SIGNATURE), ("service", "ac2dm"), ("Token", &code), ("ACCESS_TOKEN", "1"),
        ("add_account", "1"), ("get_accountid", "1"), ("droidguard_results", "null")])?;
    let (Some(email), Some(token)) = (answer.get("Email"), answer.get("Token")) else { return Err("Google sent no account".into()); };
    save(&store(), &serde_json::json!({"email": email, "token": token, "android_id": device}).to_string())
}

/// Write short-lived credentials for the game to `path`.
fn mint(path: &Path) -> Result<()> {
    let account: serde_json::Value = serde_json::from_str(&fs::read_to_string(store())?)?;
    let part = |name: &str| account[name].as_str().ok_or("the saved account is damaged");
    let (email, token, device) = (part("email")?, part("token")?, part("android_id")?);
    let common = [("androidId", device), ("app", PACKAGE), ("client_sig", SIGNATURE), ("is_called_from_account_manager", "1"), ("Email", email), ("Token", token)];
    let with = |more: &[(&str, &str)]| auth(&[&common[..], more].concat());
    let games = with(&[("service", "oauth2:https://www.googleapis.com/auth/games_lite"), ("include_granted_scopes", "1")])?;
    let games = games.get("Auth").ok_or("Google wants consent for Play Games")?;
    let service = format!("audience:server:client_id:{CLIENT}");
    let identity = with(&[("service", &service), ("oauth2_include_email", "1"), ("oauth2_include_profile", "0"), ("include_granted_scopes", "0")])?;
    let identity = identity.get("Auth").ok_or("Google sent no ID token")?;
    let claims = identity.split('.').nth(1).ok_or("Google sent no ID token")?;
    let claims: serde_json::Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(claims.trim_end_matches('='))?)?;
    if claims["aud"] != CLIENT { return Err("the ID token is for another game".into()); }
    let me: serde_json::Value = ureq::get("https://www.googleapis.com/games/v1/players/me").timeout(Duration::from_secs(20)).set("Authorization", &format!("OAuth {games}"))
        .call().ok().and_then(|r| r.into_string().ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mut text = String::new();
    for (name, value) in [("id_token", identity.as_str()), ("email", email), ("player_id", me["playerId"].as_str().unwrap_or("")), ("display_name", me["displayName"].as_str().unwrap_or("")),
        ("icon", me["avatarImageUrl"].as_str().unwrap_or(""))] {
        text += &format!("{name}={}\n", value.split_whitespace().collect::<Vec<_>>().join(" "));
    }
    save(path, &text)
}

pub fn mint_and_log(path: &Path, log: &mut fs::File) {
    let _ = match mint(path) { Ok(()) => writeln!(log, "signed in"), Err(error) => writeln!(log, "Google sign-in failed: {error}") };
}

type Object = *mut c_void;
/// A function of GTK, WebKit or a library they use.
macro_rules! call {
    ($library:expr, $name:literal ( $($value:expr => $kind:ty),* ) $(-> $result:ty)?) => {{
        let function = libc::dlsym($library, $name.as_ptr());
        if function.is_null() { eprintln!("missing {:?}", $name); std::process::exit(1); }
        std::mem::transmute::<Object, unsafe extern "C" fn($($kind),*) $(-> $result)?>(function)($($value),*)
    }};
}

struct Page { library: Object, view: Object, address: Object, cookies: Object, window: Object, done: bool }

/// Shows Google's sign-in page and prints the code that it ends with.
/// This is a program of its own, so a problem in WebKit cannot take the game along.
pub fn window() -> Result<()> {
    unsafe extern "C" fn moved(_: Object, _: Object, page: *mut Page) {
        let p = &*page;
        let uri = call!(p.library, c"webkit_web_view_get_uri"(p.view => Object) -> *const c_char);
        if uri.is_null() { return; }
        let uri = CStr::from_ptr(uri).to_string_lossy();
        let host = std::ffi::CString::new(uri.splitn(4, '/').take(3).collect::<Vec<_>>().join("/")).unwrap_or_default();
        call!(p.library, c"gtk_label_set_text"(p.address => Object, host.as_ptr() => *const c_char));
    }
    unsafe extern "C" fn closed(_: Object, page: *mut Page) { call!((*page).library, c"gtk_main_quit"()); }
    unsafe extern "C" fn found(manager: Object, result: Object, page: *mut Page) {
        #[repr(C)]
        struct List { data: Object, next: *mut List }
        let p = &mut *page;
        let mut cookie = call!(p.library, c"webkit_cookie_manager_get_cookies_finish"(manager => Object, result => Object, ptr::null_mut() => Object) -> *mut List);
        while !cookie.is_null() && !p.done {
            let get = |value: Object| CStr::from_ptr(value.cast::<c_char>()).to_string_lossy();
            let name = get(call!(p.library, c"soup_cookie_get_name"((*cookie).data => Object) -> Object));
            let value = get(call!(p.library, c"soup_cookie_get_value"((*cookie).data => Object) -> Object));
            if name == "oauth_token" && !value.is_empty() {
                print!("{value}");
                p.done = true;
                call!(p.library, c"gtk_widget_destroy"(p.window => Object));
            }
            cookie = (*cookie).next;
        }
    }
    unsafe extern "C" fn poll(page: *mut Page) -> c_int {
        let p = &*page;
        if !p.done {
            call!(p.library, c"webkit_cookie_manager_get_cookies"(p.cookies => Object, c"https://accounts.google.com/".as_ptr() => *const c_char, ptr::null_mut() => Object,
                found => unsafe extern "C" fn(Object, Object, *mut Page), page => *mut Page));
        }
        c_int::from(!p.done)
    }
    // SAFETY: the signatures are those of GTK 3, WebKitGTK 4.1 and libsoup 3, and
    // everything runs on this thread. `page` lives until the process ends.
    unsafe {
        let l = libc::dlopen(c"libwebkit2gtk-4.1.so.0".as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL);
        if l.is_null() { return Err("Signing in needs WebKitGTK 4.1 (libwebkit2gtk-4.1-0 or webkit2gtk-4.1)".into()); }
        if call!(l, c"gtk_init_check"(ptr::null_mut() => Object, ptr::null_mut() => Object) -> c_int) == 0 { return Err("no display".into()); }
        let context = call!(l, c"webkit_web_context_new_ephemeral"() -> Object); // Nothing from this page is kept.
        let cookies = call!(l, c"webkit_web_context_get_cookie_manager"(context => Object) -> Object);
        call!(l, c"webkit_cookie_manager_set_accept_policy"(cookies => Object, 0 => c_int)); // Always
        let view = call!(l, c"webkit_web_view_new_with_context"(context => Object) -> Object);
        let settings = call!(l, c"webkit_web_view_get_settings"(view => Object) -> Object);
        call!(l, c"webkit_settings_set_hardware_acceleration_policy"(settings => Object, 2 => c_int)); // Never
        let window = call!(l, c"gtk_window_new"(0 => c_int) -> Object);
        call!(l, c"gtk_window_set_title"(window => Object, c"Sign in to Google for Among Us".as_ptr() => *const c_char));
        call!(l, c"gtk_window_set_default_size"(window => Object, 520 => c_int, 760 => c_int));
        let address = call!(l, c"gtk_label_new"(ptr::null() => *const c_char) -> Object);
        call!(l, c"gtk_label_set_selectable"(address => Object, 1 => c_int));
        call!(l, c"gtk_label_set_ellipsize"(address => Object, 3 => c_int));
        let rows = call!(l, c"gtk_box_new"(1 => c_int, 0 => c_int) -> Object);
        for (child, fill, space) in [(address, 0, 6), (view, 1, 0)] {
            call!(l, c"gtk_box_pack_start"(rows => Object, child => Object, fill => c_int, fill => c_int, space => c_uint));
        }
        call!(l, c"gtk_container_add"(window => Object, rows => Object));
        let page = Box::into_raw(Box::new(Page { library: l, view, address, cookies, window, done: false }));
        for (object, signal, handler) in [(view, c"notify::uri", moved as *const () as Object), (window, c"destroy", closed as *const () as Object)] {
            call!(l, c"g_signal_connect_data"(object => Object, signal.as_ptr() => *const c_char, handler => Object, page.cast() => Object, ptr::null_mut() => Object, 0 => c_int) -> usize);
        }
        call!(l, c"g_timeout_add"(500 => c_uint, poll => unsafe extern "C" fn(*mut Page) -> c_int, page => *mut Page) -> c_uint);
        call!(l, c"webkit_web_view_load_uri"(view => Object, c"https://accounts.google.com/EmbeddedSetup".as_ptr() => *const c_char));
        call!(l, c"gtk_widget_show_all"(window => Object));
        call!(l, c"gtk_main"());
    }
    Ok(())
}
