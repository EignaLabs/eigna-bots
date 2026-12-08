use std::path::{Path, PathBuf};

pub const ACCESSIBILITY_REINSTALL_HINT: &str = "Already toggled ON? After reinstalling, select Eigna Bots in Accessibility, click -, then + to re-add /Applications/Eigna Bots.app and click Re-check.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionKind {
    ScreenRecording,
    Accessibility,
    FullDiskAccess,
    Microphone,
    Notifications,
}

impl PermissionKind {
    pub const ALL: [PermissionKind; 5] = [
        PermissionKind::ScreenRecording,
        PermissionKind::Accessibility,
        PermissionKind::FullDiskAccess,
        PermissionKind::Microphone,
        PermissionKind::Notifications,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::ScreenRecording => "screen-recording",
            Self::Accessibility => "accessibility",
            Self::FullDiskAccess => "full-disk-access",
            Self::Microphone => "microphone",
            Self::Notifications => "notifications",
        }
    }

    pub fn settings_url(self) -> &'static str {
        match self {
            Self::ScreenRecording => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
            }
            Self::Accessibility => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
            }
            Self::FullDiskAccess => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"
            }
            Self::Microphone => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone"
            }
            Self::Notifications => {
                "x-apple.systempreferences:com.apple.Notifications-Settings.extension"
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionStatus {
    Granted,
    ActionNeeded,
    Optional,
}

impl PermissionStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Granted => "Granted",
            Self::ActionNeeded => "Action needed",
            Self::Optional => "Optional",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionItem {
    pub kind: PermissionKind,
    pub title: &'static str,
    pub description: &'static str,
    pub drag_drop_hint: &'static str,
    pub required: bool,
    pub settings_url: &'static str,
    pub status: PermissionStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionsSnapshot {
    pub items: Vec<PermissionItem>,
}

impl PermissionsSnapshot {
    /// Deterministic unchecked snapshot for tests, fixtures, and initial state before live probing.
    pub fn default_unchecked() -> Self {
        Self::from_live_flags(false, false)
    }

    /// Probes macOS native privacy APIs without reading secret files or spawning OS dialogs.
    pub fn check_live() -> Self {
        Self::from_live_flags(
            check_screen_recording_access(),
            check_accessibility_access(),
        )
    }

    /// Builds a snapshot from explicit Screen Recording and Accessibility check results.
    pub fn from_live_flags(screen_recording_granted: bool, accessibility_granted: bool) -> Self {
        let items = vec![
            PermissionItem {
                kind: PermissionKind::ScreenRecording,
                title: "Screen Recording",
                description: "See your screen when you ask.",
                drag_drop_hint: "Drag Eigna Bots.app into Screen Recording.",
                required: true,
                settings_url: PermissionKind::ScreenRecording.settings_url(),
                status: if screen_recording_granted {
                    PermissionStatus::Granted
                } else {
                    PermissionStatus::ActionNeeded
                },
            },
            PermissionItem {
                kind: PermissionKind::Accessibility,
                title: "Accessibility",
                description: "Click and type when you approve.",
                drag_drop_hint: if accessibility_granted {
                    "Granted."
                } else {
                    ACCESSIBILITY_REINSTALL_HINT
                },
                required: true,
                settings_url: PermissionKind::Accessibility.settings_url(),
                status: if accessibility_granted {
                    PermissionStatus::Granted
                } else {
                    PermissionStatus::ActionNeeded
                },
            },
            PermissionItem {
                kind: PermissionKind::FullDiskAccess,
                title: "Full Disk Access",
                description: "Read files across folders.",
                drag_drop_hint: "Drag Eigna Bots.app into Full Disk Access.",
                required: false,
                settings_url: PermissionKind::FullDiskAccess.settings_url(),
                status: PermissionStatus::Optional,
            },
            PermissionItem {
                kind: PermissionKind::Microphone,
                title: "Microphone",
                description: "Voice dictation.",
                drag_drop_hint: "Enable Eigna Bots in Microphone.",
                required: false,
                settings_url: PermissionKind::Microphone.settings_url(),
                status: PermissionStatus::Optional,
            },
            PermissionItem {
                kind: PermissionKind::Notifications,
                title: "Notifications",
                description: "Alerts when tasks finish.",
                drag_drop_hint: "Allow alerts in Notifications.",
                required: false,
                settings_url: PermissionKind::Notifications.settings_url(),
                status: PermissionStatus::Optional,
            },
        ];
        Self { items }
    }

    pub fn required_granted_count(&self) -> usize {
        self.items
            .iter()
            .filter(|item| item.required && item.status == PermissionStatus::Granted)
            .count()
    }

    pub fn required_total_count(&self) -> usize {
        self.items.iter().filter(|item| item.required).count()
    }

    pub fn all_required_granted(&self) -> bool {
        let total = self.required_total_count();
        total > 0 && self.required_granted_count() == total
    }

    pub fn summary_label(&self) -> String {
        format!(
            "{} of {} required permissions granted",
            self.required_granted_count(),
            self.required_total_count()
        )
    }
}

/// Walks up from `.../Eigna Bots.app/Contents/MacOS/eigna-bots-desktop` to `.../Eigna Bots.app`,
/// falling back to `exe` when running an unbundled development binary.
pub fn app_bundle_path_from_exe(exe: &Path) -> PathBuf {
    for ancestor in exe.ancestors() {
        if ancestor.extension().and_then(|ext| ext.to_str()) == Some("app") {
            return ancestor.to_path_buf();
        }
    }
    exe.to_path_buf()
}

/// Returns the OS-native command and arguments to open a URL or local path.
pub fn open_command_spec(target: &str, os: &str) -> (&'static str, Vec<String>) {
    match os {
        "macos" => ("open", vec![target.to_string()]),
        "windows" => (
            "cmd",
            vec![
                "/C".to_string(),
                "start".to_string(),
                String::new(),
                target.to_string(),
            ],
        ),
        _ => ("xdg-open", vec![target.to_string()]),
    }
}

/// Prevents Windows from spawning or flashing a stray console window when launching background
/// helper subprocesses from the native GUI executable (`CREATE_NO_WINDOW = 0x0800_0000`).
pub fn configure_background_command(cmd: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Opens a URL or local filesystem path using the platform's default opener
/// (`open` on macOS, `xdg-open` on Linux, `cmd /C start` on Windows).
pub fn open_target(target: &str) -> Result<(), String> {
    let (program, args) = open_command_spec(target, std::env::consts::OS);
    let mut cmd = std::process::Command::new(program);
    configure_background_command(&mut cmd);
    cmd.args(&args)
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Could not open {target} via {program}: {err}"))
}

/// Returns the platform-specific command to reveal `path` in Finder / Explorer / file manager.
pub fn reveal_path_command_spec(path: &str, os: &str) -> (&'static str, Vec<String>) {
    match os {
        "macos" => ("open", vec!["-R".to_string(), path.to_string()]),
        "windows" => ("explorer", vec![format!("/select,{path}")]),
        _ => {
            let parent = Path::new(path)
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| path.to_string());
            ("xdg-open", vec![parent])
        }
    }
}

/// Reveals a local file in Finder (macOS), Explorer (Windows), or default file manager (Linux).
pub fn reveal_path_in_file_manager(path: &str) -> Result<(), String> {
    let (program, args) = reveal_path_command_spec(path, std::env::consts::OS);
    let mut cmd = std::process::Command::new(program);
    configure_background_command(&mut cmd);
    cmd.args(&args)
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Could not reveal {path} via {program}: {err}"))
}

/// Returns the platform-specific command to preview/open `path` cleanly.
/// Never invokes `qlmanage -p` on macOS (which crashes on macOS 26); uses native `open`
/// so videos open directly in QuickTime Player with full audio.
pub fn quick_look_command_spec(path: &str, os: &str) -> (&'static str, Vec<String>) {
    open_command_spec(path, os)
}

/// Previews/opens a local media file using the OS default handler (never `qlmanage -p`).
pub fn quick_look_target(path: &str) -> Result<(), String> {
    let (program, args) = quick_look_command_spec(path, std::env::consts::OS);
    let mut cmd = std::process::Command::new(program);
    configure_background_command(&mut cmd);
    cmd.args(&args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Could not open file via {program}: {err}"))
}

/// Ensures `dir` exists and opens it in the OS file manager. Not called during unit tests.
pub fn open_config_directory(dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir)
        .map_err(|err| format!("Could not prepare folder {}: {err}", dir.display()))?;
    open_target(&dir.to_string_lossy())?;
    Ok(dir.to_path_buf())
}

/// Opens the matching macOS System Settings pane. Not called during unit tests.
pub fn open_system_settings(kind: PermissionKind) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        open_target(kind.settings_url())
            .map_err(|err| format!("Could not open System Settings: {err}"))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = kind;
        Err("System Settings deep links are only available on macOS.".into())
    }
}

/// Reveals `Eigna Bots.app` (or the current binary in dev) in Finder so users can drag and drop
/// it straight into System Settings. Not called during unit tests.
pub fn reveal_app_in_finder() -> Result<PathBuf, String> {
    let exe = std::env::current_exe()
        .map_err(|err| format!("Could not resolve current executable path: {err}"))?;
    let target = app_bundle_path_from_exe(&exe);

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("-R")
            .arg(&target)
            .spawn()
            .map(|_| target)
            .map_err(|err| format!("Could not reveal Eigna Bots in Finder: {err}"))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = target;
        Err("Revealing the app bundle in Finder is only available on macOS.".into())
    }
}

#[cfg(target_os = "macos")]
#[repr(C)]
struct CfOpaque {
    _private: [u8; 0],
}

#[cfg(target_os = "macos")]
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFBooleanTrue: *const std::ffi::c_void;
    static kCFTypeDictionaryKeyCallBacks: CfOpaque;
    static kCFTypeDictionaryValueCallBacks: CfOpaque;
    fn CFDictionaryCreate(
        allocator: *const std::ffi::c_void,
        keys: *const *const std::ffi::c_void,
        values: *const *const std::ffi::c_void,
        num_values: isize,
        key_callbacks: *const std::ffi::c_void,
        value_callbacks: *const std::ffi::c_void,
    ) -> *const std::ffi::c_void;
    fn CFRelease(cf: *const std::ffi::c_void);
}

#[cfg(target_os = "macos")]
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
}

#[cfg(target_os = "macos")]
#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    static kAXTrustedCheckOptionPrompt: *const std::ffi::c_void;
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: *const std::ffi::c_void) -> u8;
}

#[cfg(target_os = "macos")]
fn check_screen_recording_access() -> bool {
    // SAFETY: CGPreflightScreenCaptureAccess is a thread-safe CoreGraphics C function
    // taking no arguments that returns whether the process has Screen Recording access.
    unsafe { CGPreflightScreenCaptureAccess() }
}

#[cfg(not(target_os = "macos"))]
fn check_screen_recording_access() -> bool {
    false
}

#[cfg(target_os = "macos")]
fn check_accessibility_access() -> bool {
    // SAFETY: AXIsProcessTrusted is a thread-safe ApplicationServices C function
    // taking no arguments that returns whether the process is a trusted accessibility client.
    unsafe { AXIsProcessTrusted() }
}

#[cfg(not(target_os = "macos"))]
fn check_accessibility_access() -> bool {
    false
}

/// Checks Accessibility trust and asks macOS to prompt/register the exact running binary
/// using `AXIsProcessTrustedWithOptions` with `kAXTrustedCheckOptionPrompt = kCFBooleanTrue`.
/// Never called during unit tests.
#[cfg(target_os = "macos")]
pub fn prompt_accessibility_access() -> bool {
    // SAFETY: Creates a 1-entry immutable CFDictionary with Apple's global
    // `kAXTrustedCheckOptionPrompt` key and `kCFBooleanTrue` value, passes it to
    // `AXIsProcessTrustedWithOptions`, and immediately releases the dictionary.
    unsafe {
        let keys = [kAXTrustedCheckOptionPrompt];
        let values = [kCFBooleanTrue];
        let options = CFDictionaryCreate(
            std::ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            1,
            std::ptr::addr_of!(kCFTypeDictionaryKeyCallBacks).cast::<std::ffi::c_void>(),
            std::ptr::addr_of!(kCFTypeDictionaryValueCallBacks).cast::<std::ffi::c_void>(),
        );
        if options.is_null() {
            return AXIsProcessTrusted();
        }
        let trusted = AXIsProcessTrustedWithOptions(options) != 0;
        CFRelease(options);
        trusted
    }
}

#[cfg(not(target_os = "macos"))]
pub fn prompt_accessibility_access() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_macos_system_settings_deep_links() {
        assert_eq!(
            PermissionKind::ScreenRecording.settings_url(),
            "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
        );
        assert_eq!(
            PermissionKind::Accessibility.settings_url(),
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        );
        assert_eq!(
            PermissionKind::FullDiskAccess.settings_url(),
            "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"
        );
        assert_eq!(
            PermissionKind::Microphone.settings_url(),
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone"
        );
        assert_eq!(
            PermissionKind::Notifications.settings_url(),
            "x-apple.systempreferences:com.apple.Notifications-Settings.extension"
        );
    }

    #[test]
    fn default_unchecked_snapshot_includes_all_five_permissions_with_metadata() {
        let snapshot = PermissionsSnapshot::default_unchecked();
        assert_eq!(snapshot.items.len(), 5);
        assert_eq!(snapshot.required_total_count(), 2);
        assert_eq!(snapshot.required_granted_count(), 0);
        assert!(!snapshot.all_required_granted());
        assert_eq!(
            snapshot.summary_label(),
            "0 of 2 required permissions granted"
        );

        for (item, expected_kind) in snapshot.items.iter().zip(PermissionKind::ALL.iter()) {
            assert_eq!(item.kind, *expected_kind);
            assert_eq!(item.settings_url, expected_kind.settings_url());
            assert!(!item.title.is_empty());
            assert!(!item.description.is_empty());
            assert!(!item.drag_drop_hint.is_empty());
        }

        assert_eq!(snapshot.items[0].status, PermissionStatus::ActionNeeded);
        assert!(snapshot.items[0].required);
        assert_eq!(snapshot.items[1].status, PermissionStatus::ActionNeeded);
        assert!(snapshot.items[1].required);
        for optional_item in &snapshot.items[2..] {
            assert!(!optional_item.required);
            assert_eq!(optional_item.status, PermissionStatus::Optional);
        }
    }

    #[test]
    fn required_permission_counts_and_completion_transitions() {
        let none = PermissionsSnapshot::from_live_flags(false, false);
        assert_eq!(none.required_granted_count(), 0);
        assert_eq!(none.required_total_count(), 2);
        assert!(!none.all_required_granted());
        assert_eq!(none.summary_label(), "0 of 2 required permissions granted");

        let only_screen = PermissionsSnapshot::from_live_flags(true, false);
        assert_eq!(only_screen.required_granted_count(), 1);
        assert!(!only_screen.all_required_granted());
        assert_eq!(only_screen.items[0].status, PermissionStatus::Granted);
        assert_eq!(only_screen.items[1].status, PermissionStatus::ActionNeeded);
        assert_eq!(
            only_screen.summary_label(),
            "1 of 2 required permissions granted"
        );

        let only_ax = PermissionsSnapshot::from_live_flags(false, true);
        assert_eq!(only_ax.required_granted_count(), 1);
        assert!(!only_ax.all_required_granted());
        assert_eq!(only_ax.items[0].status, PermissionStatus::ActionNeeded);
        assert_eq!(only_ax.items[1].status, PermissionStatus::Granted);
        assert!(none.items[1]
            .drag_drop_hint
            .contains("Already toggled ON? After reinstalling"));
        assert_ne!(
            only_ax.items[1].drag_drop_hint,
            ACCESSIBILITY_REINSTALL_HINT
        );

        let both = PermissionsSnapshot::from_live_flags(true, true);
        assert_eq!(both.required_granted_count(), 2);
        assert_eq!(both.required_total_count(), 2);
        assert!(both.all_required_granted());
        assert_eq!(both.items[0].status, PermissionStatus::Granted);
        assert_eq!(both.items[1].status, PermissionStatus::Granted);
        assert_eq!(both.summary_label(), "2 of 2 required permissions granted");
    }

    #[test]
    fn app_bundle_path_resolves_dot_app_and_falls_back_to_dev_binary() {
        let bundled = Path::new("/Applications/Eigna Bots.app/Contents/MacOS/eigna-bots-desktop");
        assert_eq!(
            app_bundle_path_from_exe(bundled),
            PathBuf::from("/Applications/Eigna Bots.app")
        );

        let user_bundle =
            Path::new("/Users/alex/Downloads/Eigna Bots.app/Contents/MacOS/eigna-bots-desktop");
        assert_eq!(
            app_bundle_path_from_exe(user_bundle),
            PathBuf::from("/Users/alex/Downloads/Eigna Bots.app")
        );

        let dev_binary = Path::new("/Users/alex/projects/target/debug/eigna-bots-desktop");
        assert_eq!(
            app_bundle_path_from_exe(dev_binary),
            PathBuf::from("/Users/alex/projects/target/debug/eigna-bots-desktop")
        );
    }

    #[test]
    fn status_labels_match_ui_copy() {
        assert_eq!(PermissionStatus::Granted.label(), "Granted");
        assert_eq!(PermissionStatus::ActionNeeded.label(), "Action needed");
        assert_eq!(PermissionStatus::Optional.label(), "Optional");
    }

    #[test]
    fn open_command_spec_resolves_per_operating_system() {
        assert_eq!(
            open_command_spec("https://bots.eigna.ai", "macos"),
            ("open", vec!["https://bots.eigna.ai".to_string()])
        );
        assert_eq!(
            open_command_spec("/tmp/vault", "linux"),
            ("xdg-open", vec!["/tmp/vault".to_string()])
        );
        assert_eq!(
            open_command_spec("C:\\Users\\alex\\.config\\eigna-bots", "windows"),
            (
                "cmd",
                vec![
                    "/C".to_string(),
                    "start".to_string(),
                    String::new(),
                    "C:\\Users\\alex\\.config\\eigna-bots".to_string(),
                ]
            )
        );
    }

    #[test]
    fn quick_look_command_spec_never_invokes_qlmanage_on_macos() {
        let (program, args) = quick_look_command_spec("/tmp/studio-clip.mp4", "macos");
        assert_ne!(program, "qlmanage");
        assert_eq!(program, "open");
        assert_eq!(args, vec!["/tmp/studio-clip.mp4".to_string()]);
    }

    #[test]
    fn configure_background_command_and_windows_gui_subsystem_prevent_console_window() {
        let mut cmd = std::process::Command::new("eigna-helper");
        cmd.arg("--check");
        let configured = configure_background_command(&mut cmd);
        assert_eq!(configured.get_program(), "eigna-helper");
        let args: Vec<&std::ffi::OsStr> = configured.get_args().collect();
        assert_eq!(args, vec![std::ffi::OsStr::new("--check")]);

        let main_rs = include_str!("main.rs");
        let first_line = main_rs.lines().next().unwrap_or("").trim();
        assert_eq!(
            first_line, r#"#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]"#,
            "main.rs must opt into the native Windows GUI subsystem in release builds"
        );

        let nsi = include_str!("../scripts/eigna-bots.nsi");
        assert!(
            nsi.contains(r#"$INSTDIR\eigna-bots-desktop.exe"#),
            "NSIS installer must target eigna-bots-desktop.exe directly"
        );
        assert!(
            !nsi.to_ascii_lowercase().contains("cmd.exe"),
            "NSIS shortcuts must never wrap the GUI binary in cmd.exe"
        );
    }
}
