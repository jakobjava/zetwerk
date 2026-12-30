//! Read the desktop's motion preference once, before the first frame.
//! The override also works in a compositor without a settings daemon.
use std::path::Path;
use std::process::Command;

fn disabled(value: &str) -> bool {
    matches!(value.trim(), "0" | "0.0" | "false" | "off")
}

pub(super) fn reduced() -> bool {
    if let Some(value) = std::env::var_os("ZETWERK_REDUCED_MOTION") {
        return !disabled(&value.to_string_lossy());
    }
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".config")))
    {
        for file in ["gtk-4.0/settings.ini", "gtk-3.0/settings.ini", "kdeglobals"] {
            if std::fs::read_to_string(dir.join(file)).is_ok_and(|s| {
                s.lines()
                    .filter_map(|line| line.split_once('='))
                    .any(|(key, value)| {
                        matches!(
                            key.trim(),
                            "gtk-enable-animations" | "AnimationDurationFactor"
                        ) && disabled(value)
                    })
            }) {
                return true;
            }
        }
    }
    std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some()
        && Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "enable-animations"])
            .output()
            .is_ok_and(|out| {
                out.status.success() && disabled(&String::from_utf8_lossy(&out.stdout))
            })
}
