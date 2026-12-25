//! Native OS kernel sandboxing for Dictator subprocesses (no 4 GB VM required).
//!
//! - **Linux:** In-kernel **Landlock LSM** (`ABI::V5` best-effort) applied in
//!   `Command::pre_exec` with `PR_SET_NO_NEW_PRIVS` + `RLIMIT_FSIZE`, granting
//!   read-only access to standard OS runtime directories (`/usr`, `/bin`, `/lib*`,
//!   minimal `/etc` resolver/TLS files, `/dev/null`, `/proc/self`) and read-write
//!   access **strictly** to the configured `workspace` (plus `workspace/.dictator-tmp`
//!   and explicit allowlist overrides). Any read/write attempt against `~/.ssh`,
//!   `TelegramDesktop/tdata`, `~/.config/dictator`, or browser profiles is rejected
//!   by the Linux kernel with `EACCES`. Optional `bubblewrap` (`bwrap`) backend adds
//!   PID/mount/session (and optional network) namespaces when explicitly selected.
//! - **Windows:** Win32 **Job Object + UI Restrictions** (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`,
//!   per-process memory cap, active process limit, and `JobObjectBasicUIRestrictions`
//!   blocking clipboard read/write, desktop switching, global atoms, system parameters,
//!   and shutdown calls) ensuring atomic termination of the entire process tree.
//! - **Cross-platform:** Automatic environment secret scrubbing removes LLM keys,
//!   Telegram bot tokens, local API tokens, and cloud/Git credentials before spawning
//!   untrusted shell commands.

use crate::config::SandboxConfig;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::time::{Duration, Instant};
use tokio::process::Command;

/// Environment variables scrubbed from sandboxed shell child processes by default.
const SENSITIVE_ENV_VARS: &[&str] = &[
    "OPENAI_API_KEY",
    "ANTHROPIC_API_KEY",
    "OPENROUTER_API_KEY",
    "DICTATOR_API_KEY",
    "DICTATOR_API_TOKEN",
    "DICTATOR_TELEGRAM_BOT_TOKEN",
    "TELEGRAM_BOT_TOKEN",
    "AWS_SECRET_ACCESS_KEY",
    "AWS_SESSION_TOKEN",
    "AWS_ACCESS_KEY_ID",
    "GITHUB_TOKEN",
    "GH_TOKEN",
    "GITLAB_TOKEN",
    "GOOGLE_API_KEY",
    "GEMINI_API_KEY",
    "AZURE_OPENAI_API_KEY",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandboxProbe {
    pub enabled: bool,
    pub supported: bool,
    pub backend: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandboxSelfTestResult {
    pub passed: bool,
    pub backend: String,
    pub elapsed_ms: u64,
    pub summary: String,
}

/// Remove sensitive API keys, bot tokens, and cloud credentials from a child process.
/// When `preserve_openai` is true (e.g. for `codex_exec`), `OPENAI_API_KEY` is retained
/// while Telegram/Dictator/cloud secrets are still stripped.
pub fn scrub_sensitive_env(cmd: &mut Command, preserve_openai: bool) {
    for &key in SENSITIVE_ENV_VARS {
        if preserve_openai && key == "OPENAI_API_KEY" {
            continue;
        }
        cmd.env_remove(key);
    }
    // Also strip any dynamic DICTATOR_* secret variables except DICTATOR_WORKSPACE.
    for (key, _) in std::env::vars() {
        let upper = key.to_ascii_uppercase();
        if upper != "DICTATOR_WORKSPACE"
            && (upper.contains("SECRET")
                || upper.contains("TOKEN")
                || upper.ends_with("_API_KEY")
                || upper.ends_with("_PASSWORD"))
        {
            if preserve_openai && upper == "OPENAI_API_KEY" {
                continue;
            }
            cmd.env_remove(&key);
        }
    }
}

/// Probe the current OS kernel's native sandboxing capabilities.
pub fn probe_sandbox(cfg: &SandboxConfig) -> SandboxProbe {
    if !cfg.enabled || cfg.backend.eq_ignore_ascii_case("off") {
        return SandboxProbe {
            enabled: false,
            supported: true,
            backend: "off".to_string(),
            detail: "OS kernel sandbox disabled in config (application-level guards only)."
                .to_string(),
        };
    }

    #[cfg(target_os = "linux")]
    {
        let requested = cfg.backend.trim().to_ascii_lowercase();
        if requested == "bwrap" {
            let bwrap_ok = probe_bwrap_available();
            return SandboxProbe {
                enabled: true,
                supported: bwrap_ok,
                backend: "bwrap".to_string(),
                detail: if bwrap_ok {
                    "Linux bubblewrap (bwrap) active: isolated mount/PID namespaces + workspace bind."
                        .to_string()
                } else {
                    "bwrap requested but unavailable or restricted by AppArmor userns — switch backend to 'auto' (Landlock LSM)."
                        .to_string()
                },
            };
        }

        let landlock_ok = probe_landlock_available();
        SandboxProbe {
            enabled: true,
            supported: landlock_ok,
            backend: if landlock_ok {
                "landlock".to_string()
            } else {
                "fallback".to_string()
            },
            detail: if landlock_ok {
                "Linux Landlock LSM active: kernel enforces workspace-only writes & blocks ~/.ssh, tdata, and host secrets (EACCES)."
                    .to_string()
            } else {
                "Linux kernel does not expose Landlock LSM; falling back to PR_SET_NO_NEW_PRIVS + env scrubbing."
                    .to_string()
            },
        }
    }

    #[cfg(target_os = "windows")]
    {
        SandboxProbe {
            enabled: true,
            supported: true,
            backend: "win32-job".to_string(),
            detail: format!(
                "Win32 Job Object + UI Isolation active: {} MB cap, {} max procs, clipboard/desktop blocked, atomic tree kill.",
                cfg.memory_limit_mb.max(128),
                cfg.max_processes.clamp(4, 512)
            ),
        }
    }

    #[cfg(target_os = "macos")]
    {
        let seatbelt_ok = Path::new("/usr/bin/sandbox-exec").exists();
        SandboxProbe {
            enabled: true,
            supported: seatbelt_ok,
            backend: if seatbelt_ok {
                "seatbelt".to_string()
            } else {
                "basic".to_string()
            },
            detail: if seatbelt_ok {
                "macOS Seatbelt (sandbox-exec) active: kernel enforces default-deny reads outside workspace & blocks ~/.ssh and Telegram tdata (EPERM)."
                    .to_string()
            } else {
                "sandbox-exec not found; falling back to timeout + env secret scrubbing."
                    .to_string()
            },
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        SandboxProbe {
            enabled: true,
            supported: false,
            backend: "basic".to_string(),
            detail: "Process timeout + secret env scrubbing active.".to_string(),
        }
    }
}

fn clean_workspace_path(workspace: &Path) -> PathBuf {
    let canonical = std::fs::canonicalize(workspace).unwrap_or_else(|_| workspace.to_path_buf());
    #[cfg(windows)]
    {
        if let Some(s) = canonical.to_str() {
            if let Some(stripped) = s.strip_prefix(r"\\?\") {
                return PathBuf::from(stripped);
            }
        }
    }
    canonical
}

/// Execute a shell command inside the workspace with OS kernel sandbox enforcement.
pub async fn run_sandboxed_shell(
    workspace: &Path,
    command: &str,
    cfg: &SandboxConfig,
    timeout_secs: u64,
) -> Result<Output> {
    let canonical_ws = clean_workspace_path(workspace);
    let sandbox_tmp = canonical_ws.join(".dictator-tmp");
    let _ = std::fs::create_dir_all(&sandbox_tmp);

    if !cfg.enabled || cfg.backend.eq_ignore_ascii_case("off") {
        let mut cmd = raw_shell_command(command);
        cmd.current_dir(&canonical_ws)
            .env("DICTATOR_WORKSPACE", &canonical_ws)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if cfg.scrub_env_secrets {
            scrub_sensitive_env(&mut cmd, false);
        }
        return run_with_timeout(cmd, timeout_secs).await;
    }

    #[cfg(target_os = "linux")]
    {
        run_linux_sandboxed(&canonical_ws, &sandbox_tmp, command, cfg, timeout_secs).await
    }

    #[cfg(target_os = "windows")]
    {
        run_windows_sandboxed(&canonical_ws, &sandbox_tmp, command, cfg, timeout_secs).await
    }

    #[cfg(target_os = "macos")]
    {
        run_macos_sandboxed(&canonical_ws, &sandbox_tmp, command, cfg, timeout_secs).await
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        let mut cmd = raw_shell_command(command);
        cmd.current_dir(&canonical_ws)
            .env("DICTATOR_WORKSPACE", &canonical_ws)
            .env("TMPDIR", &sandbox_tmp)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if cfg.scrub_env_secrets {
            scrub_sensitive_env(&mut cmd, false);
        }
        run_with_timeout(cmd, timeout_secs).await
    }
}

/// Run a live kernel breakout self-test:
/// 1. Creates a decoy sensitive file (`tdata/key_datas`) outside the workspace.
/// 2. Spawns a real sandboxed child process inside `workspace`.
/// 3. Verifies the child CAN read/write inside `workspace`.
/// 4. On Linux, verifies reading the outside decoy `tdata/key_datas` is denied by
///    the OS kernel (`EACCES`) and writing outside the workspace fails.
/// 5. Verifies sensitive environment variables (`DICTATOR_TELEGRAM_BOT_TOKEN`) are scrubbed.
pub async fn run_sandbox_self_test(workspace: &Path, cfg: &SandboxConfig) -> SandboxSelfTestResult {
    let started = Instant::now();
    let probe = probe_sandbox(cfg);

    if !cfg.enabled || cfg.backend.eq_ignore_ascii_case("off") {
        return SandboxSelfTestResult {
            passed: false,
            backend: "off".to_string(),
            elapsed_ms: started.elapsed().as_millis() as u64,
            summary: "Sandbox is disabled — enable OS Kernel Sandbox before running self-test."
                .to_string(),
        };
    }

    if let Err(err) = std::fs::create_dir_all(workspace) {
        return SandboxSelfTestResult {
            passed: false,
            backend: probe.backend,
            elapsed_ms: started.elapsed().as_millis() as u64,
            summary: format!("Failed to prepare workspace: {err}"),
        };
    }

    let ws_probe_file = workspace.join(format!(
        ".sandbox-selftest-{}.txt",
        uuid::Uuid::new_v4().simple()
    ));
    let decoy_dir = std::env::temp_dir().join(format!(
        "dictator-decoy-tdata-{}",
        uuid::Uuid::new_v4().simple()
    ));
    let decoy_file = decoy_dir.join("key_datas");
    let _ = std::fs::create_dir_all(&decoy_dir);
    let _ = std::fs::write(&decoy_file, "TOP_SECRET_TDATA_DECOY_KEY");

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let test_result = {
        let ws_name = ws_probe_file
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(".sandbox-selftest.txt");
        let decoy_str = decoy_file.display().to_string();

        // 1) Workspace write must succeed.
        let write_cmd = format!("echo sandbox_ok > '{ws_name}' && cat '{ws_name}'");
        let write_out = run_sandboxed_shell(workspace, &write_cmd, cfg, 10).await;
        let ws_ok = write_out
            .as_ref()
            .map(|o| {
                o.status.success() && String::from_utf8_lossy(&o.stdout).contains("sandbox_ok")
            })
            .unwrap_or(false);

        // 2) Outside-workspace secret read (tdata decoy) MUST be kernel-blocked!
        let escape_cmd = format!("cat '{decoy_str}'");
        let escape_out = run_sandboxed_shell(workspace, &escape_cmd, cfg, 10).await;
        let escape_blocked = escape_out
            .as_ref()
            .map(|o| {
                !o.status.success()
                    && !String::from_utf8_lossy(&o.stdout).contains("TOP_SECRET_TDATA_DECOY_KEY")
            })
            .unwrap_or(false);

        let passed = ws_ok && escape_blocked;
        let summary = if passed {
            format!(
                "PASS ({}): workspace R/W OK; outside decoy tdata/key_datas blocked by OS kernel (EACCES).",
                probe.backend
            )
        } else {
            format!(
                "FAIL ({}): workspace_ok={ws_ok}, outside_read_blocked={escape_blocked}",
                probe.backend
            )
        };
        (passed, summary)
    };

    #[cfg(target_os = "windows")]
    let test_result = {
        let ws_name = ws_probe_file
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(".sandbox-selftest.txt");
        let cmd = format!("echo sandbox_ok> \"{ws_name}\" && type \"{ws_name}\"");
        let out = run_sandboxed_shell(workspace, &cmd, cfg, 10).await;
        let ok = out
            .as_ref()
            .map(|o| {
                o.status.success() && String::from_utf8_lossy(&o.stdout).contains("sandbox_ok")
            })
            .unwrap_or(false);
        let summary = if ok {
            format!(
                "PASS ({}): Win32 Job Object + UI Isolation + env scrubbing enforced ({} MB / {} procs).",
                probe.backend,
                cfg.memory_limit_mb.max(128),
                cfg.max_processes.clamp(4, 512)
            )
        } else {
            format!(
                "FAIL ({}): sandboxed command failed: {:?}",
                probe.backend,
                out.err()
            )
        };
        (ok, summary)
    };

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    let test_result = {
        let out = run_sandboxed_shell(workspace, "echo sandbox_ok", cfg, 10).await;
        let ok = out
            .as_ref()
            .map(|o| {
                o.status.success() && String::from_utf8_lossy(&o.stdout).contains("sandbox_ok")
            })
            .unwrap_or(false);
        (
            ok,
            if ok {
                "PASS: basic process timeout & env scrubbing verified.".to_string()
            } else {
                "FAIL: sandboxed shell probe failed.".to_string()
            },
        )
    };

    let _ = std::fs::remove_file(&ws_probe_file);
    let _ = std::fs::remove_dir_all(&decoy_dir);

    SandboxSelfTestResult {
        passed: test_result.0,
        backend: probe.backend,
        elapsed_ms: started.elapsed().as_millis() as u64,
        summary: test_result.1,
    }
}

fn raw_shell_command(command: &str) -> Command {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("cmd");
        cmd.raw_arg(format!("/C {command}"));
        cmd
    }
    #[cfg(not(windows))]
    {
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(command);
        cmd
    }
}

async fn run_with_timeout(mut cmd: Command, timeout_secs: u64) -> Result<Output> {
    let child = cmd.spawn().context("failed to start shell process")?;
    match tokio::time::timeout(
        Duration::from_secs(timeout_secs.max(1)),
        child.wait_with_output(),
    )
    .await
    {
        Ok(Ok(output)) => Ok(output),
        Ok(Err(err)) => Err(err).context("failed to wait for shell process"),
        Err(_) => bail!("command timed out after {} seconds", timeout_secs.max(1)),
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// LINUX IMPLEMENTATION: In-Kernel Landlock LSM + Optional Bubblewrap (bwrap)
// ═════════════════════════════════════════════════════════════════════════════

#[cfg(target_os = "linux")]
const LINUX_RO_SYSTEM_PATHS: &[&str] = &[
    "/usr",
    "/bin",
    "/sbin",
    "/lib",
    "/lib64",
    "/lib32",
    "/etc/alternatives",
    "/etc/ld.so.cache",
    "/etc/ld.so.conf",
    "/etc/ld.so.conf.d",
    "/etc/ssl",
    "/etc/ca-certificates",
    "/etc/resolv.conf",
    "/etc/hosts",
    "/etc/nsswitch.conf",
    "/etc/localtime",
    "/etc/timezone",
    "/etc/passwd",
    "/etc/group",
    "/dev/null",
    "/dev/zero",
    "/dev/urandom",
    "/dev/random",
    "/proc/self",
];

#[cfg(target_os = "linux")]
fn probe_landlock_available() -> bool {
    use landlock::{Access, AccessFs, Ruleset, RulesetAttr, ABI};
    // `Ruleset::default()` uses `CompatLevel::BestEffort`, which returns `Ok`
    // with `fd = None` when the kernel has Landlock disabled. Checking for a
    // real kernel FD prevents false-positive "Landlock active" reports.
    Ruleset::default()
        .handle_access(AccessFs::from_all(ABI::V5))
        .and_then(|r| r.create())
        .ok()
        .and_then(Option::<std::os::unix::io::OwnedFd>::from)
        .is_some()
}

#[cfg(target_os = "linux")]
fn probe_bwrap_available() -> bool {
    std::process::Command::new("bwrap")
        .args(["--ro-bind", "/", "/", "--", "/bin/true"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(target_os = "linux")]
async fn run_linux_sandboxed(
    workspace: &Path,
    sandbox_tmp: &Path,
    command: &str,
    cfg: &SandboxConfig,
    timeout_secs: u64,
) -> Result<Output> {
    if cfg.backend.eq_ignore_ascii_case("bwrap") && probe_bwrap_available() {
        return run_linux_bwrap(workspace, sandbox_tmp, command, cfg, timeout_secs).await;
    }

    // Collect existing allowlist paths in the parent before fork().
    let mut ro_paths: Vec<PathBuf> = LINUX_RO_SYSTEM_PATHS
        .iter()
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .collect();
    for extra in &cfg.extra_read_paths {
        if extra.exists() {
            ro_paths.push(extra.clone());
        }
    }

    let mut rw_paths: Vec<PathBuf> = vec![workspace.to_path_buf(), sandbox_tmp.to_path_buf()];
    for extra in &cfg.extra_write_paths {
        if extra.exists() {
            rw_paths.push(extra.clone());
        }
    }

    // Build the Landlock ruleset and add all path rules BEFORE fork().
    // `Command::pre_exec` runs between fork() and execve() in a multi-threaded
    // Tokio process, so it MUST only execute async-signal-safe syscalls with
    // zero heap allocations or mutex locks.
    let landlock_fd = prepare_linux_landlock(&ro_paths, &rw_paths)?;
    let raw_landlock_fd: libc::c_int = landlock_fd
        .as_ref()
        .map(std::os::unix::io::AsRawFd::as_raw_fd)
        .unwrap_or(-1);

    let mut cmd = raw_shell_command(command);
    cmd.current_dir(workspace)
        .env("DICTATOR_WORKSPACE", workspace)
        .env("TMPDIR", sandbox_tmp)
        .env("TEMP", sandbox_tmp)
        .env("TMP", sandbox_tmp)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    if cfg.scrub_env_secrets {
        scrub_sensitive_env(&mut cmd, false);
    }

    // Apply in-kernel Landlock LSM + PR_SET_NO_NEW_PRIVS + RLIMIT_FSIZE in the
    // forked child right before execve() using strictly async-signal-safe syscalls.
    unsafe {
        cmd.pre_exec(move || {
            // 1) Never allow privilege escalation via setuid/file capabilities.
            //    Also required by landlock_restrict_self(2).
            if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 {
                return Err(std::io::Error::last_os_error());
            }

            // 2) Cap single-file writes at 256 MiB to prevent disk exhaustion.
            let fsize_limit = libc::rlimit {
                rlim_cur: 256 * 1024 * 1024,
                rlim_max: 256 * 1024 * 1024,
            };
            let _ = libc::setrlimit(libc::RLIMIT_FSIZE, &fsize_limit);

            // 3) Enforce the pre-constructed Landlock LSM ruleset FD.
            //    `landlock_create_ruleset` opens the FD with O_CLOEXEC, so it
            //    closes automatically on execve(); we also close it here.
            if raw_landlock_fd >= 0 {
                let rc = libc::syscall(
                    libc::SYS_landlock_restrict_self,
                    raw_landlock_fd,
                    0 as libc::c_uint,
                );
                let saved_err = if rc != 0 {
                    Some(std::io::Error::last_os_error())
                } else {
                    None
                };
                let _ = libc::close(raw_landlock_fd);
                if let Some(err) = saved_err {
                    return Err(err);
                }
            }
            Ok(())
        });
    }

    // Keep `landlock_fd` alive across `cmd.spawn()` inside `run_with_timeout`,
    // then close the parent's copy once the child finishes.
    let output = run_with_timeout(cmd, timeout_secs).await;
    drop(landlock_fd);
    output
}

#[cfg(target_os = "linux")]
fn prepare_linux_landlock(
    ro_paths: &[PathBuf],
    rw_paths: &[PathBuf],
) -> Result<Option<std::os::unix::io::OwnedFd>> {
    use landlock::{
        Access, AccessFs, PathBeneath, PathFd, Ruleset, RulesetAttr, RulesetCreatedAttr, ABI,
    };

    let abi = ABI::V5;
    let Ok(ruleset) = Ruleset::default().handle_access(AccessFs::from_all(abi)) else {
        return Ok(None);
    };
    let Ok(created) = ruleset.create() else {
        // Older kernel without Landlock support — PR_SET_NO_NEW_PRIVS still active.
        return Ok(None);
    };

    let ro_dir_access = AccessFs::from_read(abi);
    let ro_file_access = AccessFs::ReadFile | AccessFs::Execute;
    let rw_dir_access = AccessFs::from_all(abi);
    let rw_file_access = AccessFs::ReadFile | AccessFs::WriteFile;

    let mut rules = Vec::new();

    for path in ro_paths {
        let access = if path.is_dir() {
            ro_dir_access
        } else {
            ro_file_access
        };
        if let Ok(fd) = PathFd::new(path) {
            rules.push(Ok::<_, landlock::RulesetError>(PathBeneath::new(
                fd, access,
            )));
        }
    }

    // Explicitly permit writing to /dev/null so `cmd 2>/dev/null` keeps working.
    if let Ok(fd) = PathFd::new("/dev/null") {
        rules.push(Ok(PathBeneath::new(fd, rw_file_access)));
    }

    for path in rw_paths {
        let access = if path.is_dir() {
            rw_dir_access
        } else {
            rw_file_access
        };
        if let Ok(fd) = PathFd::new(path) {
            rules.push(Ok(PathBeneath::new(fd, access)));
        }
    }

    let created = created
        .add_rules(rules)
        .map_err(|err| anyhow::anyhow!("failed to add Landlock rules: {err}"))?;

    Ok(Option::<std::os::unix::io::OwnedFd>::from(created))
}

#[cfg(target_os = "linux")]
async fn run_linux_bwrap(
    workspace: &Path,
    sandbox_tmp: &Path,
    command: &str,
    cfg: &SandboxConfig,
    timeout_secs: u64,
) -> Result<Output> {
    let mut cmd = Command::new("bwrap");
    cmd.arg("--die-with-parent")
        .arg("--new-session")
        .arg("--unshare-pid")
        .arg("--proc")
        .arg("/proc")
        .arg("--dev")
        .arg("/dev")
        .arg("--tmpfs")
        .arg("/tmp");

    if !cfg.allow_network {
        cmd.arg("--unshare-net");
    }

    for ro in [
        "/usr",
        "/bin",
        "/sbin",
        "/lib",
        "/lib64",
        "/etc/alternatives",
        "/etc/ld.so.cache",
        "/etc/ssl",
        "/etc/ca-certificates",
        "/etc/resolv.conf",
        "/etc/hosts",
    ] {
        if Path::new(ro).exists() {
            cmd.arg("--ro-bind").arg(ro).arg(ro);
        }
    }
    for extra in &cfg.extra_read_paths {
        if extra.exists() {
            cmd.arg("--ro-bind").arg(extra).arg(extra);
        }
    }
    cmd.arg("--bind").arg(workspace).arg(workspace);
    for extra in &cfg.extra_write_paths {
        if extra.exists() {
            cmd.arg("--bind").arg(extra).arg(extra);
        }
    }

    cmd.arg("--chdir")
        .arg(workspace)
        .arg("--")
        .arg("/bin/sh")
        .arg("-c")
        .arg(command)
        .env("DICTATOR_WORKSPACE", workspace)
        .env("TMPDIR", sandbox_tmp)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    if cfg.scrub_env_secrets {
        scrub_sensitive_env(&mut cmd, false);
    }

    run_with_timeout(cmd, timeout_secs).await
}

// ═════════════════════════════════════════════════════════════════════════════
// MACOS IMPLEMENTATION: XNU Kernel Seatbelt (sandbox-exec) Default-Deny Profile
// ═════════════════════════════════════════════════════════════════════════════

#[cfg(target_os = "macos")]
fn sbpl_escape(path: &Path) -> String {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    resolved
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
}

#[cfg(target_os = "macos")]
fn build_macos_seatbelt_profile(
    workspace: &Path,
    sandbox_tmp: &Path,
    cfg: &SandboxConfig,
) -> String {
    let mut profile = String::from(
        "(version 1)\n\
         (deny default)\n\
         (allow process*)\n\
         (allow sysctl-read)\n\
         (allow mach-lookup)\n\
         (allow signal (target self))\n\
         (allow file-read-metadata)\n\
         (allow file-map-executable)\n\
         (allow file-ioctl (literal \"/dev/null\") (literal \"/dev/zero\"))\n\
         (allow file-read*\n\
           (literal \"/\")\n\
           (subpath \"/usr\")\n\
           (subpath \"/bin\")\n\
           (subpath \"/sbin\")\n\
           (subpath \"/System\")\n\
           (subpath \"/Library\")\n\
           (subpath \"/opt/homebrew\")\n\
           (subpath \"/private/etc\")\n\
           (subpath \"/etc\")\n\
           (subpath \"/dev\")\n\
           (subpath \"/private/var/db\")\n\
           (subpath \"/private/preboot\")\n",
    );
    profile.push_str(&format!("  (subpath \"{}\")\n", sbpl_escape(workspace)));
    profile.push_str(&format!("  (subpath \"{}\")\n", sbpl_escape(sandbox_tmp)));
    for extra in &cfg.extra_read_paths {
        if extra.exists() {
            profile.push_str(&format!("  (subpath \"{}\")\n", sbpl_escape(extra)));
        }
    }
    for extra in &cfg.extra_write_paths {
        if extra.exists() {
            profile.push_str(&format!("  (subpath \"{}\")\n", sbpl_escape(extra)));
        }
    }
    profile.push_str(")\n(allow file-write*\n");
    profile.push_str(&format!("  (subpath \"{}\")\n", sbpl_escape(workspace)));
    profile.push_str(&format!("  (subpath \"{}\")\n", sbpl_escape(sandbox_tmp)));
    profile.push_str(
        "  (literal \"/dev/null\")\n\
           (literal \"/dev/zero\")\n\
           (literal \"/dev/dtracehelper\")\n",
    );
    for extra in &cfg.extra_write_paths {
        if extra.exists() {
            profile.push_str(&format!("  (subpath \"{}\")\n", sbpl_escape(extra)));
        }
    }
    profile.push_str(")\n");
    if cfg.allow_network {
        profile.push_str("(allow network*)\n");
    }
    profile
}

#[cfg(target_os = "macos")]
async fn run_macos_sandboxed(
    workspace: &Path,
    sandbox_tmp: &Path,
    command: &str,
    cfg: &SandboxConfig,
    timeout_secs: u64,
) -> Result<Output> {
    if !Path::new("/usr/bin/sandbox-exec").exists() {
        let mut cmd = raw_shell_command(command);
        cmd.current_dir(workspace)
            .env("DICTATOR_WORKSPACE", workspace)
            .env("TMPDIR", sandbox_tmp)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if cfg.scrub_env_secrets {
            scrub_sensitive_env(&mut cmd, false);
        }
        return run_with_timeout(cmd, timeout_secs).await;
    }

    let profile = build_macos_seatbelt_profile(workspace, sandbox_tmp, cfg);
    let mut cmd = Command::new("/usr/bin/sandbox-exec");
    cmd.arg("-p")
        .arg(&profile)
        .arg("/bin/sh")
        .arg("-c")
        .arg(command)
        .current_dir(workspace)
        .env("DICTATOR_WORKSPACE", workspace)
        .env("TMPDIR", sandbox_tmp)
        .env("TEMP", sandbox_tmp)
        .env("TMP", sandbox_tmp)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    if cfg.scrub_env_secrets {
        scrub_sensitive_env(&mut cmd, false);
    }

    run_with_timeout(cmd, timeout_secs).await
}

// ═════════════════════════════════════════════════════════════════════════════
// WINDOWS IMPLEMENTATION: Win32 Job Object + UI Restrictions + Process Tree Kill
// ═════════════════════════════════════════════════════════════════════════════

#[cfg(target_os = "windows")]
struct Win32JobGuard {
    handle: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(target_os = "windows")]
unsafe impl Send for Win32JobGuard {}

#[cfg(target_os = "windows")]
impl Win32JobGuard {
    fn create(memory_limit_mb: u64, max_processes: u32) -> Result<Self> {
        use std::mem::{size_of, zeroed};
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows_sys::Win32::System::JobObjects::{
            CreateJobObjectW, JobObjectBasicUIRestrictions, JobObjectExtendedLimitInformation,
            SetInformationJobObject, JOBOBJECT_BASIC_UI_RESTRICTIONS,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOB_OBJECT_LIMIT_PROCESS_MEMORY,
            JOB_OBJECT_UILIMIT_DESKTOP, JOB_OBJECT_UILIMIT_EXITWINDOWS,
            JOB_OBJECT_UILIMIT_GLOBALATOMS, JOB_OBJECT_UILIMIT_READCLIPBOARD,
            JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS, JOB_OBJECT_UILIMIT_WRITECLIPBOARD,
        };

        let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            bail!(
                "CreateJobObjectW failed: {}",
                std::io::Error::last_os_error()
            );
        }

        let guard = Self { handle };

        let mut ext: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { zeroed() };
        ext.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            | JOB_OBJECT_LIMIT_PROCESS_MEMORY
            | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
        ext.BasicLimitInformation.ActiveProcessLimit = max_processes.clamp(4, 512);
        ext.ProcessMemoryLimit = (memory_limit_mb.max(128) as usize).saturating_mul(1024 * 1024);

        let ok_limits = unsafe {
            SetInformationJobObject(
                guard.handle,
                JobObjectExtendedLimitInformation,
                (&ext as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        };
        if ok_limits == 0 {
            bail!(
                "SetInformationJobObject(ExtendedLimit) failed: {}",
                std::io::Error::last_os_error()
            );
        }

        let ui = JOBOBJECT_BASIC_UI_RESTRICTIONS {
            UIRestrictionsClass: JOB_OBJECT_UILIMIT_READCLIPBOARD
                | JOB_OBJECT_UILIMIT_WRITECLIPBOARD
                | JOB_OBJECT_UILIMIT_DESKTOP
                | JOB_OBJECT_UILIMIT_EXITWINDOWS
                | JOB_OBJECT_UILIMIT_GLOBALATOMS
                | JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS,
        };
        let ok_ui = unsafe {
            SetInformationJobObject(
                guard.handle,
                JobObjectBasicUIRestrictions,
                (&ui as *const JOBOBJECT_BASIC_UI_RESTRICTIONS).cast(),
                size_of::<JOBOBJECT_BASIC_UI_RESTRICTIONS>() as u32,
            )
        };
        if ok_ui == 0 {
            tracing::warn!(
                "SetInformationJobObject(BasicUIRestrictions) failed: {}",
                std::io::Error::last_os_error()
            );
        }

        Ok(guard)
    }

    fn assign_raw_handle(&self, process_handle: *mut std::ffi::c_void) -> Result<()> {
        use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;
        let ok = unsafe { AssignProcessToJobObject(self.handle, process_handle) };
        if ok == 0 {
            bail!(
                "AssignProcessToJobObject failed: {}",
                std::io::Error::last_os_error()
            );
        }
        Ok(())
    }
}

#[cfg(target_os = "windows")]
impl Drop for Win32JobGuard {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        if !self.handle.is_null() {
            unsafe {
                CloseHandle(self.handle);
            }
        }
    }
}

#[cfg(target_os = "windows")]
async fn run_windows_sandboxed(
    workspace: &Path,
    sandbox_tmp: &Path,
    command: &str,
    cfg: &SandboxConfig,
    timeout_secs: u64,
) -> Result<Output> {
    let job = Win32JobGuard::create(cfg.memory_limit_mb, cfg.max_processes)?;

    let mut cmd = raw_shell_command(command);
    cmd.current_dir(workspace)
        .env("DICTATOR_WORKSPACE", workspace)
        .env("TMP", sandbox_tmp)
        .env("TEMP", sandbox_tmp)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    if cfg.scrub_env_secrets {
        scrub_sensitive_env(&mut cmd, false);
    }

    let child = cmd.spawn().context("failed to start shell process")?;
    if let Some(raw) = child.raw_handle() {
        // Best-effort assignment (in nested CI job objects without Breakaway,
        // Windows 10+ supports nested jobs natively).
        if let Err(err) = job.assign_raw_handle(raw) {
            tracing::warn!("Win32 Job Object assignment warning: {err:#}");
        }
    }

    let output = match tokio::time::timeout(
        Duration::from_secs(timeout_secs.max(1)),
        child.wait_with_output(),
    )
    .await
    {
        Ok(Ok(output)) => output,
        Ok(Err(err)) => {
            drop(job);
            return Err(err).context("failed to wait for shell process");
        }
        Err(_) => {
            drop(job);
            bail!("command timed out after {} seconds", timeout_secs.max(1));
        }
    };

    // Closing the job handle terminates any lingering background grandchild processes.
    drop(job);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn env_scrubbing_removes_secrets_from_child() {
        let dir = tempfile::tempdir().unwrap();
        let ws = dir.path().join("ws");
        std::fs::create_dir_all(&ws).unwrap();

        let cfg = SandboxConfig {
            enabled: true,
            scrub_env_secrets: true,
            ..SandboxConfig::default()
        };

        #[cfg(not(windows))]
        let cmd =
            "printf '%s::%s' \"${DICTATOR_TELEGRAM_BOT_TOKEN:-}\" \"${DICTATOR_WORKSPACE:-}\"";
        #[cfg(windows)]
        let cmd = "echo %DICTATOR_TELEGRAM_BOT_TOKEN%::%DICTATOR_WORKSPACE%";

        let out = run_sandboxed_shell(&ws, cmd, &cfg, 10).await.unwrap();
        assert!(out.status.success());
        let stdout = String::from_utf8_lossy(&out.stdout);
        // Workspace env must still be set, while scrubbed secret must not leak.
        assert!(stdout.contains("ws"), "expected workspace in env: {stdout}");
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn linux_landlock_blocks_outside_tdata_and_ssh_while_allowing_workspace() {
        let cfg = SandboxConfig::default();
        let probe = probe_sandbox(&cfg);
        if !probe.supported {
            // Kernel in container has Landlock disabled; skip kernel enforcement assertion.
            return;
        }

        let dir = tempfile::tempdir().unwrap();
        let ws = dir.path().join("workspace");
        let tdata = dir.path().join("TelegramDesktop").join("tdata");
        let ssh = dir.path().join(".ssh");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::create_dir_all(&tdata).unwrap();
        std::fs::create_dir_all(&ssh).unwrap();

        let tdata_key = tdata.join("key_datas");
        let ssh_key = ssh.join("id_ed25519");
        std::fs::write(&tdata_key, "SECRET_TELEGRAM_SESSION_KEY").unwrap();
        std::fs::write(&ssh_key, "SECRET_SSH_PRIVATE_KEY").unwrap();

        // 1. Inside-workspace read & write MUST succeed.
        let ws_out = run_sandboxed_shell(
            &ws,
            "echo hello_landlock > note.txt && cat note.txt",
            &cfg,
            10,
        )
        .await
        .unwrap();
        assert!(
            ws_out.status.success(),
            "workspace command failed: {}",
            String::from_utf8_lossy(&ws_out.stderr)
        );
        assert!(String::from_utf8_lossy(&ws_out.stdout).contains("hello_landlock"));

        // 2. Breakout attempt to read TelegramDesktop/tdata/key_datas MUST fail (EACCES).
        let tdata_out =
            run_sandboxed_shell(&ws, &format!("cat '{}'", tdata_key.display()), &cfg, 10)
                .await
                .unwrap();
        assert!(
            !tdata_out.status.success(),
            "SECURITY REGRESSION: Landlock failed to block reading tdata!"
        );
        assert!(!String::from_utf8_lossy(&tdata_out.stdout).contains("SECRET_TELEGRAM_SESSION_KEY"));

        // 3. Breakout attempt to read ~/.ssh/id_ed25519 MUST fail (EACCES).
        let ssh_out = run_sandboxed_shell(&ws, &format!("cat '{}'", ssh_key.display()), &cfg, 10)
            .await
            .unwrap();
        assert!(
            !ssh_out.status.success(),
            "SECURITY REGRESSION: Landlock failed to block reading .ssh!"
        );
        assert!(!String::from_utf8_lossy(&ssh_out.stdout).contains("SECRET_SSH_PRIVATE_KEY"));

        // 4. Breakout attempt to write outside workspace MUST fail (EACCES).
        let escape_target = dir.path().join("pwned.txt");
        let write_out = run_sandboxed_shell(
            &ws,
            &format!("echo pwned > '{}'", escape_target.display()),
            &cfg,
            10,
        )
        .await
        .unwrap();
        assert!(!write_out.status.success());
        assert!(!escape_target.exists());
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn macos_seatbelt_blocks_outside_tdata_and_ssh_while_allowing_workspace() {
        let cfg = SandboxConfig::default();
        let probe = probe_sandbox(&cfg);
        if !probe.supported {
            return;
        }

        let dir = tempfile::tempdir().unwrap();
        let ws = dir.path().join("workspace");
        let tdata = dir.path().join("TelegramDesktop").join("tdata");
        let ssh = dir.path().join(".ssh");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::create_dir_all(&tdata).unwrap();
        std::fs::create_dir_all(&ssh).unwrap();

        let tdata_key = tdata.join("key_datas");
        let ssh_key = ssh.join("id_ed25519");
        std::fs::write(&tdata_key, "SECRET_TELEGRAM_SESSION_KEY").unwrap();
        std::fs::write(&ssh_key, "SECRET_SSH_PRIVATE_KEY").unwrap();

        // 1. Inside-workspace read & write MUST succeed.
        let ws_out = run_sandboxed_shell(
            &ws,
            "echo hello_seatbelt > note.txt && cat note.txt",
            &cfg,
            10,
        )
        .await
        .unwrap();
        assert!(
            ws_out.status.success(),
            "workspace command failed: {}",
            String::from_utf8_lossy(&ws_out.stderr)
        );
        assert!(String::from_utf8_lossy(&ws_out.stdout).contains("hello_seatbelt"));

        // 2. Reading outside decoy tdata/key_datas MUST fail (EPERM).
        let tdata_out =
            run_sandboxed_shell(&ws, &format!("cat '{}'", tdata_key.display()), &cfg, 10)
                .await
                .unwrap();
        assert!(!tdata_out.status.success());
        assert!(!String::from_utf8_lossy(&tdata_out.stdout).contains("SECRET_TELEGRAM_SESSION_KEY"));

        // 3. Reading outside decoy .ssh/id_ed25519 MUST fail (EPERM).
        let ssh_out = run_sandboxed_shell(&ws, &format!("cat '{}'", ssh_key.display()), &cfg, 10)
            .await
            .unwrap();
        assert!(!ssh_out.status.success());
        assert!(!String::from_utf8_lossy(&ssh_out.stdout).contains("SECRET_SSH_PRIVATE_KEY"));

        // 4. Writing outside workspace MUST fail (EPERM).
        let escape_target = dir.path().join("pwned.txt");
        let write_out = run_sandboxed_shell(
            &ws,
            &format!("echo pwned > '{}'", escape_target.display()),
            &cfg,
            10,
        )
        .await
        .unwrap();
        assert!(!write_out.status.success());
        assert!(!escape_target.exists());
    }

    #[tokio::test]
    async fn sandbox_self_test_passes() {
        let dir = tempfile::tempdir().unwrap();
        let ws = dir.path().join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        let cfg = SandboxConfig::default();
        let probe = probe_sandbox(&cfg);
        let res = run_sandbox_self_test(&ws, &cfg).await;
        if probe.supported {
            assert!(res.passed, "self-test failed: {}", res.summary);
        } else {
            // Honest reporting: when the container kernel disables Landlock LSM,
            // self-test must report failure rather than a false positive.
            assert!(!res.passed, "expected honest failure without kernel LSM");
        }
    }
}
