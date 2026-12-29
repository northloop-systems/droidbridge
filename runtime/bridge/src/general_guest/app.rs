//! What this app is. The launcher lists it in /fixture/app: the package name on
//! the first line, then the file name of each split APK.
use super::{pool, Handle, Kept};
use core::{ffi::{c_char, CStr}, ptr};
use ddb_system::{File, Once};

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
/// The paths of the split APKs.
pub(super) fn splits() -> &'static [Handle] { APP.get().map_or(&[], |app| &app.splits[..app.count]) }
/// Whether a string starts with the package name, as the names of its settings do.
pub(super) unsafe fn named(text: *const c_char) -> bool {
    let package = package();
    !package.is_null() && !text.is_null() && CStr::from_ptr(text).to_bytes().starts_with(CStr::from_ptr(package.cast()).to_bytes())
}
