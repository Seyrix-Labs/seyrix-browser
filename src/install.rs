//! Per-user installation of Seyrix Browser.
//!
//! Windows: copies the running exe to `%LOCALAPPDATA%\SeyrixBrowser\App`,
//! creates Desktop and Start Menu shortcuts, and registers the app under the
//! per-user "Apps & features" list. Linux: copies the binary to
//! `~/.local/share/seyrix-browser/seyrix-browser`, links it in `~/.local/bin`,
//! and adds `.desktop` entries for the applications menu and the Desktop.

#[cfg(target_os = "windows")]
mod imp {
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// Do not show a console window for helper processes.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn local_app_data() -> Result<PathBuf, String> {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| "LOCALAPPDATA is not set.".to_string())
    }

    fn powershell(args: &[&str]) -> Result<(), String> {
        let status = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass"])
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|error| format!("could not run PowerShell: {error}"))?;
        if status.success() {
            Ok(())
        } else {
            Err("PowerShell command failed.".to_string())
        }
    }

    fn create_shortcut(link: &Path, target: &Path, working_dir: &Path, description: &str) -> Result<(), String> {
        if let Some(parent) = link.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let script = format!(
            "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{link}');\
             $s.TargetPath='{target}';\
             $s.WorkingDirectory='{dir}';\
             $s.IconLocation='{target},0';\
             $s.Description='{desc}';\
             $s.Save()",
            link = ps_escape(&link.display().to_string()),
            target = ps_escape(&target.display().to_string()),
            dir = ps_escape(&working_dir.display().to_string()),
            desc = ps_escape(description),
        );
        powershell(&["-Command", &script])
    }

    fn ps_escape(value: &str) -> String {
        value.replace('\'', "''")
    }

    pub fn install() -> Result<String, String> {
        let current = std::env::current_exe().map_err(|error| error.to_string())?;
        let install_dir = local_app_data()?.join("SeyrixBrowser").join("App");
        std::fs::create_dir_all(&install_dir).map_err(|error| error.to_string())?;
        let target = install_dir.join("seyrix-browser.exe");
        let same_file = current
            .canonicalize()
            .ok()
            .zip(target.canonicalize().ok())
            .is_some_and(|(a, b)| a == b);
        if current != target && !same_file {
            // The running exe cannot be overwritten; if it is the installed
            // copy, skip the copy.
            std::fs::copy(&current, &target)
                .map_err(|error| format!("could not copy the app: {error}"))?;
        }

        // Desktop shortcut.
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            let desktop = PathBuf::from(profile).join("Desktop");
            let link = desktop.join("Seyrix Browser.lnk");
            create_shortcut(&link, &target, &install_dir, "Seyrix Browser")?;
        }
        // Start Menu shortcut.
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let programs = PathBuf::from(appdata)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs");
            let link = programs.join("Seyrix Browser.lnk");
            create_shortcut(&link, &target, &install_dir, "Seyrix Browser")?;
        }

        // Register in Apps & features (per-user).
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\SeyrixBrowser";
        let uninstall = format!(
            "powershell -NoProfile -Command \"Remove-Item -Recurse -Force '{}'; Remove-Item -Recurse -Force '$env:APPDATA\\Microsoft\\Windows\\Start Menu\\Programs\\Seyrix Browser.lnk'; Remove-Item -Force '$env:USERPROFILE\\Desktop\\Seyrix Browser.lnk'; Remove-Item -Force 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\SeyrixBrowser'\"",
            ps_escape(&install_dir.display().to_string())
        );
        let values = [
            ("DisplayName", "Seyrix Browser".to_string()),
            ("DisplayVersion", env!("CARGO_PKG_VERSION").to_string()),
            ("Publisher", "Seyrix Labs".to_string()),
            ("InstallLocation", install_dir.display().to_string()),
            ("DisplayIcon", target.display().to_string()),
            ("UninstallString", uninstall),
            ("NoModify", "1".to_string()),
            ("NoRepair", "1".to_string()),
        ];
        for (name, value) in values {
            let status = Command::new("reg.exe")
                .args(["add", key, "/v", name, "/t", "REG_SZ", "/d", &value, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map_err(|error| format!("could not run reg.exe: {error}"))?;
            if !status.success() {
                return Err(format!("could not register {name}."));
            }
        }

        Ok(format!("Installed to {}", install_dir.display()))
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod imp {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    fn home() -> Result<PathBuf, String> {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| "HOME is not set.".to_string())
    }

    fn write_desktop_entry(link: &Path, exe: &Path) -> Result<(), String> {
        if let Some(parent) = link.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=Seyrix Browser\nComment=Seyrix Browser\nExec=\"{}\" %U\nTerminal=false\nCategories=Network;WebBrowser;\n",
            exe.display()
        );
        fs::write(link, entry).map_err(|error| error.to_string())?;
        fs::set_permissions(link, fs::Permissions::from_mode(0o755))
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn install() -> Result<String, String> {
        let current = std::env::current_exe().map_err(|error| error.to_string())?;
        let home = home()?;
        let install_dir = home.join(".local").join("share").join("seyrix-browser");
        fs::create_dir_all(&install_dir).map_err(|error| error.to_string())?;
        let target = install_dir.join("seyrix-browser");
        let same_file = current
            .canonicalize()
            .ok()
            .zip(target.canonicalize().ok())
            .is_some_and(|(a, b)| a == b);
        if current != target && !same_file {
            fs::copy(&current, &target)
                .map_err(|error| format!("could not copy the app: {error}"))?;
        }
        fs::set_permissions(&target, fs::Permissions::from_mode(0o755))
            .map_err(|error| error.to_string())?;

        // Command launcher on PATH for many desktops.
        let bin_dir = home.join(".local").join("bin");
        fs::create_dir_all(&bin_dir).map_err(|error| error.to_string())?;
        let bin_link = bin_dir.join("seyrix-browser");
        let _ = fs::remove_file(&bin_link);
        std::os::unix::fs::symlink(&target, &bin_link)
            .map_err(|error| format!("could not create launcher link: {error}"))?;

        // Applications menu entry.
        let applications = home
            .join(".local")
            .join("share")
            .join("applications")
            .join("seyrix-browser.desktop");
        write_desktop_entry(&applications, &target)?;

        // Desktop shortcut when a Desktop folder exists. GNOME also needs the
        // file marked as trusted; ignore errors when gio is not installed.
        let desktop_dir = home.join("Desktop");
        if desktop_dir.is_dir() {
            let desktop_link = desktop_dir.join("seyrix-browser.desktop");
            write_desktop_entry(&desktop_link, &target)?;
            let _ = std::process::Command::new("gio")
                .args(["set", &desktop_link.display().to_string(), "metadata::trusted", "true"])
                .status();
        }

        Ok(format!("Installed to {}", target.display()))
    }
}

#[cfg(not(any(target_os = "windows", all(unix, not(target_os = "macos")))))]
mod imp {
    pub fn install() -> Result<String, String> {
        Err("Installing is not supported on this system.".to_string())
    }
}

/// Install Seyrix Browser for the current user.
pub fn install() -> Result<String, String> {
    imp::install()
}
