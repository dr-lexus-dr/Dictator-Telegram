use anyhow::{Context, Result};
use std::path::Path;
use sysinfo::{Disks, System};

#[derive(Debug, Clone, Default)]
pub struct SystemMetrics {
    pub cpu_percent: f32,
    pub cpu_cores: usize,
    pub mem_used_gb: f32,
    pub mem_total_gb: f32,
    pub mem_fraction: f32,
    pub disk_used_gb: f32,
    pub disk_total_gb: f32,
    pub disk_fraction: f32,
    pub os_label: String,
}

pub struct MetricsSampler {
    sys: System,
    disks: Disks,
}

impl MetricsSampler {
    pub fn new() -> Self {
        let mut sys = System::new();
        sys.refresh_cpu_all();
        sys.refresh_memory();
        let disks = Disks::new_with_refreshed_list();
        Self { sys, disks }
    }

    pub fn sample(&mut self) -> SystemMetrics {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.disks.refresh(true);

        let cpu_percent = self.sys.global_cpu_usage().clamp(0.0, 100.0);
        let cpu_cores = self.sys.cpus().len().max(1);

        let total_mem = self.sys.total_memory().max(1) as f32;
        let used_mem = self.sys.used_memory() as f32;
        let mem_total_gb = total_mem / 1_073_741_824.0;
        let mem_used_gb = used_mem / 1_073_741_824.0;
        let mem_fraction = (used_mem / total_mem).clamp(0.0, 1.0);

        let (disk_used_gb, disk_total_gb, disk_fraction) = self
            .disks
            .iter()
            .max_by_key(|d| d.total_space())
            .map(|d| {
                let total = d.total_space().max(1) as f32;
                let used = (d.total_space().saturating_sub(d.available_space())) as f32;
                (
                    used / 1_073_741_824.0,
                    total / 1_073_741_824.0,
                    (used / total).clamp(0.0, 1.0),
                )
            })
            .unwrap_or((0.0, 1.0, 0.0));

        let os_label = format!(
            "{} {}",
            System::name().unwrap_or_else(|| std::env::consts::OS.to_string()),
            System::os_version().unwrap_or_default()
        )
        .trim()
        .to_string();

        SystemMetrics {
            cpu_percent,
            cpu_cores,
            mem_used_gb,
            mem_total_gb,
            mem_fraction,
            disk_used_gb,
            disk_total_gb,
            disk_fraction,
            os_label,
        }
    }
}

pub fn platform_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else if cfg!(target_os = "linux") {
        "Linux"
    } else {
        "Desktop"
    }
}

pub fn copy_to_clipboard(text: &str) -> Result<()> {
    let mut clipboard = arboard::Clipboard::new().context("clipboard unavailable")?;
    clipboard
        .set_text(text.to_string())
        .context("failed to write text to clipboard")?;
    Ok(())
}

pub fn read_from_clipboard() -> Result<String> {
    let mut clipboard = arboard::Clipboard::new().context("clipboard unavailable")?;
    clipboard
        .get_text()
        .context("clipboard does not contain text")
}

pub fn open_path_or_url(target: &str) -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", target])
            .spawn()
            .with_context(|| format!("failed to open {target}"))?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(target)
            .spawn()
            .with_context(|| format!("failed to open {target}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(target)
            .spawn()
            .with_context(|| format!("failed to open {target}"))?;
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        let _ = target;
    }
    Ok(())
}

pub fn open_folder(path: &Path) -> Result<()> {
    std::fs::create_dir_all(path).ok();
    open_path_or_url(&path.display().to_string())
}

/// Configures OS-native autostart on Linux (`~/.config/autostart/dictator.desktop`)
/// and Windows (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`).
pub fn set_open_at_login(enabled: bool) -> Result<()> {
    let exe = std::env::current_exe().context("failed to resolve current executable path")?;
    #[cfg(target_os = "linux")]
    {
        let dir = dirs::config_dir()
            .unwrap_or_else(|| Path::new(".").to_path_buf())
            .join("autostart");
        let desktop = dir.join("dictator.desktop");
        if enabled {
            std::fs::create_dir_all(&dir)?;
            let contents = format!(
                "[Desktop Entry]\nType=Application\nName=Dictator\nComment=Personal AI Assistant\nExec=\"{}\"\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
                exe.display()
            );
            std::fs::write(&desktop, contents)?;
        } else if desktop.exists() {
            std::fs::remove_file(&desktop).ok();
        }
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        if enabled {
            std::process::Command::new("reg")
                .args([
                    "add",
                    key,
                    "/v",
                    "Dictator",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &format!("\"{}\"", exe.display()),
                    "/f",
                ])
                .status()
                .context("failed to register Windows autostart")?;
        } else {
            let _ = std::process::Command::new("reg")
                .args(["delete", key, "/v", "Dictator", "/f"])
                .status();
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        let dir = dirs::home_dir()
            .unwrap_or_else(|| Path::new(".").to_path_buf())
            .join("Library")
            .join("LaunchAgents");
        let plist = dir.join("io.github.dr-lexus-dr.dictator.plist");
        if enabled {
            std::fs::create_dir_all(&dir)?;
            let contents = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
                 <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
                 <plist version=\"1.0\"><dict>\n\
                   <key>Label</key><string>io.github.dr-lexus-dr.dictator</string>\n\
                   <key>ProgramArguments</key><array><string>{}</string></array>\n\
                   <key>RunAtLoad</key><true/>\n\
                 </dict></plist>\n",
                exe.display()
            );
            std::fs::write(&plist, contents)?;
        } else if plist.exists() {
            std::fs::remove_file(&plist).ok();
        }
        Ok(())
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        let _ = (enabled, exe);
        Ok(())
    }
}
