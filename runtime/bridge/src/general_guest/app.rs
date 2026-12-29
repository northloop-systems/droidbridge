//! What this app is and where it has its files. The launcher lists it in
//! /fixture/app: the package name on the first line, then the file name of each
//! split APK.
use super::{args::Args, log::{note, note_text}, methods::{self, method, Method}, patch, pool, Handle, Kept};
use core::{ffi::{c_char, CStr}, ptr};
use ddb_system::{File, Once};

#[derive(Clone, Copy, PartialEq)]
enum Get { Package, Archive, Folder, Path, Library, Info, Splits, Model }
static METHODS: &[Method<Get>] = &[
    method(c"getPackageName", c"()Ljava/lang/String;", Get::Package),
    method(c"getPackageCodePath", c"()Ljava/lang/String;", Get::Archive),
    method(c"getCacheDir", c"()Ljava/io/File;", Get::Folder), method(c"getFilesDir", c"()Ljava/io/File;", Get::Folder),
    method(c"getAbsolutePath", c"()Ljava/lang/String;", Get::Path), method(c"getPath", c"()Ljava/lang/String;", Get::Path),
    method(c"getCanonicalPath", c"()Ljava/lang/String;", Get::Path),
    method(c"findLibrary", c"(Ljava/lang/String;)Ljava/lang/String;", Get::Library),
    method(c"getApplicationInfo", c"()Landroid/content/pm/ApplicationInfo;", Get::Info),
    method(c"splitPublicSourceDirs", c"[Ljava/lang/String;", Get::Splits),
    // Of android.os.Build.
    method(c"MANUFACTURER", c"Ljava/lang/String;", Get::Model), method(c"MODEL", c"Ljava/lang/String;", Get::Model),
    method(c"DEVICE", c"Ljava/lang/String;", Get::Model), method(c"BRAND", c"Ljava/lang/String;", Get::Model),
    method(c"HARDWARE", c"Ljava/lang/String;", Get::Model),
];
/// The only java.io.File: a folder for this app alone.
static FOLDER: u8 = 0;
static INFO: u8 = 1;
static SPLIT_PATHS: u8 = 2;
fn at(object: &'static u8) -> Handle { ptr::from_ref(object) as Handle }

const SPLITS: usize = 8;
struct App { package: Kept, splits: [Handle; SPLITS], count: usize }
// SAFETY: The handles are texts that never change.
unsafe impl Send for App {}
// SAFETY: As above.
unsafe impl Sync for App {}
static APP: Once<App> = Once::new();

/// Returns false if there is no such list, as in the smaller fixtures.
pub(super) fn load() -> bool { APP.get_or(read).is_some() }
fn read() -> Option<App> {
    let mut text = [0; 2048];
    let size = File::open(c"/fixture/app")?.read_all(&mut text);
    let mut lines = text[..size].split(|b| *b == b'\n').take_while(|l| !l.is_empty());
    let package = Kept(pool::intern_bytes(lines.next()?)?);
    let mut app = App { package, splits: [ptr::null_mut(); SPLITS], count: 0 };
    for line in lines {
        const FOLDER: &[u8] = b"/fixture/";
        let mut path = [0; 256];
        let end = FOLDER.len() + line.len();
        path[..FOLDER.len()].copy_from_slice(FOLDER);
        path.get_mut(FOLDER.len()..end)?.copy_from_slice(line);
        *app.splits.get_mut(app.count)? = pool::intern_bytes(&path[..end])?;
        app.count += 1;
    }
    Some(app)
}
pub(super) fn package() -> Handle { APP.get().map_or(ptr::null_mut(), |app| app.package.0) }
fn splits() -> &'static [Handle] { APP.get().map_or(&[], |app| &app.splits[..app.count]) }

pub(super) fn object(h: Handle) -> bool { [&FOLDER, &INFO, &SPLIT_PATHS].iter().any(|o| at(o) == h) }
pub(super) fn class(h: Handle) -> Option<&'static CStr> { (h == at(&FOLDER)).then_some(c"java/io/File") }
pub(super) unsafe fn method_id(name: *const c_char, signature: *const c_char) -> Option<Handle> { methods::find(METHODS, name, signature) }
pub(super) unsafe fn call(method: Handle, args: Args) -> Option<Handle> {
    match methods::get(METHODS, method)? {
        Get::Package => { note_text(package().cast()); Some(package()) }
        Get::Archive => { note("the app's archive"); pool::intern_bytes(b"/base.apk") }
        Get::Folder => Some(at(&FOLDER)),
        Get::Path => pool::intern_bytes(b"/tmp"),
        Get::Library => {
            let path = Some(args.handle(0)).filter(|name| pool::contains(*name)).and_then(|name| patch::library(name.cast()))?;
            note_text(path.cast());
            Some(path)
        }
        Get::Info => Some(at(&INFO)),
        Get::Splits | Get::Model => None,
    }
}
pub(super) fn field(object: Handle, field: Handle) -> Option<Handle> {
    (object == at(&INFO) && methods::get(METHODS, field) == Some(Get::Splits)).then(|| at(&SPLIT_PATHS))
}
pub(super) fn static_field(field: Handle) -> Option<Handle> {
    if methods::get(METHODS, field)? == Get::Model { pool::intern_bytes(b"DroidBridge") } else { None }
}
pub(super) fn length(array: Handle) -> Option<i32> { (array == at(&SPLIT_PATHS)).then(|| splits().len() as i32) }
/// Null if there is no such element.
pub(super) fn element(array: Handle, index: i32) -> Option<Handle> {
    (array == at(&SPLIT_PATHS)).then(|| usize::try_from(index).ok().and_then(|i| splits().get(i)).copied().unwrap_or(ptr::null_mut()))
}
