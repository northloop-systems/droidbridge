//! The entry in the applications menu, and the program's own place.
use crate::Result;
use std::{env, fs, os::unix::fs::PermissionsExt, path::{Path, PathBuf}, process::Command};

fn program() -> Result<PathBuf> { Ok(PathBuf::from(env::var_os("HOME").ok_or("HOME is not set")?).join(".local/bin/amongusclip")) }
fn applications(data: &Path) -> Result<PathBuf> { Ok(data.parent().ok_or("no folder")?.join("applications")) }

/// A value for Exec: quoted, with the characters escaped that need it.
fn quote(path: &Path) -> String {
    let mut out = String::from("\"");
    for c in path.to_string_lossy().chars() {
        match c { '"' | '`' | '$' => { out += "\\\\"; out.push(c); } '\\' => out += "\\\\\\\\", '%' => out += "%%", _ => out.push(c) }
    }
    out + "\""
}

fn entry(program: &Path, icon: &Path) -> String {
    let (exec, icon) = (quote(program), icon.display());
    format!("[Desktop Entry]\nType=Application\nName=Among Us\nComment=Play Among Us\nExec={exec}\nIcon={icon}\nTerminal=false\nCategories=Game;\n\
        Keywords=impostor;crewmate;amongusclip;\nStartupWMClass=DroidBridge\nActions=practice;login;\n\n\
        [Desktop Action practice]\nName=Practice on The Skeld (offline)\nExec={exec} --practice\n\n[Desktop Action login]\nName=Sign in to Google again\nExec={exec} --login\n")
}

fn refresh(folder: &Path) { let _ = Command::new("update-desktop-database").arg("-q").arg(folder).status(); }

pub fn add(data: &Path) -> Result<()> {
    let (program, from) = (program()?, env::current_exe()?);
    if program != from {
        fs::create_dir_all(program.parent().ok_or("no folder")?)?;
        let new = program.with_extension("new");
        fs::copy(&from, &new)?;
        fs::set_permissions(&new, fs::Permissions::from_mode(0o755))?;
        fs::rename(new, &program)?;
    }
    let folder = applications(data)?;
    fs::create_dir_all(&folder)?;
    fs::write(folder.join("amongusclip.desktop"), entry(&program, &data.join("icon.png")))?;
    refresh(&folder);
    Ok(())
}

pub fn remove(data: &Path) -> Result<()> {
    let folder = applications(data)?;
    for path in [folder.join("amongusclip.desktop"), program()?] { if path.exists() { fs::remove_file(path)?; } }
    refresh(&folder);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_quoted() {
        assert_eq!(quote(Path::new("/home/a b/x")), "\"/home/a b/x\"");
        assert_eq!(quote(Path::new("/50%/$x")), "\"/50%%/\\\\$x\"");
        assert!(entry(Path::new("/x"), Path::new("/i.png")).contains("\nExec=\"/x\" --practice\n"));
    }
}
