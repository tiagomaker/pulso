//! Starting Pulso at login: a `Run` registry value on Windows, a LaunchAgent on macOS,
//! an XDG autostart entry on Linux.

/// The program the system should launch: the AppImage itself when running from one.
fn program() -> Result<std::path::PathBuf, String> {
    if let Some(image) = std::env::var_os("APPIMAGE").filter(|value| !value.is_empty()) {
        return Ok(image.into());
    }
    std::env::current_exe().map_err(|error| error.to_string())
}

#[cfg(windows)]
mod system {
    use std::time::Duration;

    use pulso_core::process::run_hidden;

    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

    fn reg(args: &[&str]) -> bool {
        run_hidden("reg.exe", args, Duration::from_secs(5))
            .is_some_and(|output| output.status.success())
    }

    pub fn enabled() -> bool {
        reg(&["query", KEY, "/v", "Pulso"])
    }

    pub fn set(on: bool) -> Result<(), String> {
        let done = if on {
            let command = format!(
                "\"{}\" {}",
                super::program()?.display(),
                crate::AUTOSTART_ARG
            );
            reg(&[
                "add", KEY, "/v", "Pulso", "/t", "REG_SZ", "/d", &command, "/f",
            ])
        } else {
            !enabled() || reg(&["delete", KEY, "/v", "Pulso", "/f"])
        };
        if done {
            Ok(())
        } else {
            Err("the Windows registry rejected the change".into())
        }
    }
}

#[cfg(target_os = "macos")]
mod system {
    use std::path::{Path, PathBuf};

    const LABEL: &str = "io.pulsodesktop.app";

    fn agent() -> PathBuf {
        pulso_core::sources::home_dir()
            .join("Library/LaunchAgents")
            .join(format!("{LABEL}.plist"))
    }

    fn escape(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }

    fn plist(program: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{}</string>
        <string>{}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
</dict>
</plist>
"#,
            escape(program),
            crate::AUTOSTART_ARG,
        )
    }

    /// The disk image and the read-only copy macOS runs downloaded apps from are gone at the next login.
    fn temporary(program: &Path) -> bool {
        program.starts_with("/Volumes") || program.to_string_lossy().contains("/AppTranslocation/")
    }

    pub fn enabled() -> bool {
        agent().is_file()
    }

    pub fn set(on: bool) -> Result<(), String> {
        let file = agent();
        if !on {
            return match std::fs::remove_file(&file) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    Err(error.to_string())
                }
                _ => Ok(()),
            };
        }
        let program = super::program()?;
        if temporary(&program) {
            return Err("move Pulso to the Applications folder first".into());
        }
        let text = plist(&program.to_string_lossy());
        if std::fs::read_to_string(&file).is_ok_and(|current| current == text) {
            return Ok(());
        }
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        std::fs::write(&file, text).map_err(|error| error.to_string())
    }

    #[cfg(test)]
    mod tests {
        use std::path::Path;

        #[test]
        fn escapes_the_program_path() {
            let text = super::plist("/Apps/A & <B>/pulso");
            assert!(text.contains("<string>/Apps/A &amp; &lt;B&gt;/pulso</string>"));
            assert!(text.contains("<string>--autostart</string>"));
        }

        #[test]
        fn refuses_temporary_locations() {
            let app = "Pulso.app/Contents/MacOS/pulso";
            let translocated = format!("/private/var/folders/x/AppTranslocation/y/d/{app}");
            assert!(super::temporary(Path::new(&translocated)));
            assert!(super::temporary(&Path::new("/Volumes/Pulso").join(app)));
            assert!(!super::temporary(&Path::new("/Applications").join(app)));
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod system {
    use std::path::PathBuf;

    fn entry() -> PathBuf {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| pulso_core::sources::home_dir().join(".config"));
        config.join("autostart").join("pulso.desktop")
    }

    /// Quotes an argument for `Exec`: the desktop entry spec escapes inside quotes, then escapes the string again.
    fn quote(argument: &str) -> String {
        let mut quoted = String::from("\"");
        for character in argument.chars() {
            match character {
                '"' | '`' | '$' => {
                    quoted.push_str("\\\\");
                    quoted.push(character);
                }
                '\\' => quoted.push_str("\\\\\\\\"),
                '%' => quoted.push_str("%%"),
                _ => quoted.push(character),
            }
        }
        quoted.push('"');
        quoted
    }

    pub fn enabled() -> bool {
        entry().is_file()
    }

    pub fn set(on: bool) -> Result<(), String> {
        let file = entry();
        if !on {
            return match std::fs::remove_file(&file) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    Err(error.to_string())
                }
                _ => Ok(()),
            };
        }
        let program = super::program()?;
        let text = format!(
            "[Desktop Entry]\nType=Application\nName=Pulso\nComment=Agent monitor\nExec={} {}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
            quote(&program.to_string_lossy()),
            crate::AUTOSTART_ARG,
        );
        if std::fs::read_to_string(&file).is_ok_and(|current| current == text) {
            return Ok(());
        }
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        std::fs::write(&file, text).map_err(|error| error.to_string())
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn quotes_exec_arguments() {
            assert_eq!(
                super::quote("/opt/Pulso.AppImage"),
                "\"/opt/Pulso.AppImage\""
            );
            assert_eq!(super::quote("/a b/$x\"%"), "\"/a b/\\\\$x\\\\\"%%\"");
        }
    }
}

pub fn enabled() -> bool {
    system::enabled()
}

pub fn set(on: bool) -> Result<(), String> {
    system::set(on)
}
