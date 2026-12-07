//! Synchronized native audio playback controller for inline MP4 video cards.
//!
//! ponytail: Uses macOS built-in `/usr/bin/afplay` (zero new dependencies; natively decodes
//! H.264/AAC MP4 audio tracks) restarted at frame 0 when the preview loops. Ceiling: macOS-only
//! full-clip playback without mid-clip scrubbing. Upgrade path: embedded cross-platform audio
//! decoder (`symphonia` + `cpal`) when Linux/Windows inline audio or scrubbing is needed.

use std::path::{Path, PathBuf};
#[cfg(target_os = "macos")]
use std::process::{Child, Command, Stdio};

pub const DEFAULT_INLINE_VIDEO_FRAME_MS: u64 = 95;
const MIN_INLINE_VIDEO_FRAME_MS: u64 = 65;
const MAX_INLINE_VIDEO_FRAME_MS: u64 = 250;

/// Computes the per-frame timer interval in milliseconds so the inline frame loop stays in
/// step with the clip's audio track duration when `duration_secs` is known.
pub fn inline_video_frame_interval_ms(duration_secs: Option<u32>, frame_count: usize) -> u64 {
    let Some(secs) = duration_secs.filter(|&s| s > 0) else {
        return DEFAULT_INLINE_VIDEO_FRAME_MS;
    };
    if frame_count == 0 {
        return DEFAULT_INLINE_VIDEO_FRAME_MS;
    }
    let raw_ms = ((secs as f64) * 1000.0 / (frame_count as f64)).round() as u64;
    raw_ms.clamp(MIN_INLINE_VIDEO_FRAME_MS, MAX_INLINE_VIDEO_FRAME_MS)
}

/// Running native audio child process abstraction for deterministic offline testing.
pub trait AudioChildHandle: Send {
    fn kill_and_wait(&mut self);
    fn is_running(&mut self) -> bool;
}

/// Platform audio player spawner abstraction for deterministic offline testing.
pub trait AudioProcessSpawner: Send {
    fn spawn(&self, path: &Path) -> Result<Box<dyn AudioChildHandle>, String>;
}

#[cfg(target_os = "macos")]
struct StdAudioChild {
    child: Child,
    reaped: bool,
}

#[cfg(target_os = "macos")]
impl StdAudioChild {
    fn new(child: Child) -> Self {
        Self {
            child,
            reaped: false,
        }
    }
}

#[cfg(target_os = "macos")]
impl AudioChildHandle for StdAudioChild {
    fn kill_and_wait(&mut self) {
        if self.reaped {
            return;
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.reaped = true;
    }

    fn is_running(&mut self) -> bool {
        if self.reaped {
            return false;
        }
        match self.child.try_wait() {
            Ok(None) => true,
            Ok(Some(_)) | Err(_) => {
                self.reaped = true;
                false
            }
        }
    }
}

#[cfg(target_os = "macos")]
impl Drop for StdAudioChild {
    fn drop(&mut self) {
        self.kill_and_wait();
    }
}

/// Native OS audio spawner (`/usr/bin/afplay` on macOS; quiet no-op on other platforms).
#[derive(Debug, Default)]
pub struct NativeAudioSpawner;

impl AudioProcessSpawner for NativeAudioSpawner {
    fn spawn(&self, path: &Path) -> Result<Box<dyn AudioChildHandle>, String> {
        #[cfg(target_os = "macos")]
        {
            const AFPLAY_BIN: &str = "/usr/bin/afplay";
            if !path.is_file() {
                return Err(format!("video file missing: {}", path.display()));
            }
            if !Path::new(AFPLAY_BIN).is_file() {
                return Err("native macOS audio player unavailable".into());
            }
            let child = Command::new(AFPLAY_BIN)
                .arg(path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("failed to launch native audio player: {e}"))?;
            Ok(Box::new(StdAudioChild::new(child)))
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = path;
            Err("inline native audio playback is only supported on macOS".into())
        }
    }
}

/// Manages synchronized MP4 audio playback with RAII `Drop` cleanup so child processes are
/// always killed and reaped on pause, stop, mute, thread switch, or app quit.
pub struct VideoAudioController {
    spawner: Box<dyn AudioProcessSpawner>,
    child: Option<Box<dyn AudioChildHandle>>,
    active_msg_id: Option<String>,
    active_path: Option<PathBuf>,
    muted: bool,
}

impl Default for VideoAudioController {
    fn default() -> Self {
        Self::new()
    }
}

impl VideoAudioController {
    pub fn new() -> Self {
        Self::with_spawner(Box::new(NativeAudioSpawner))
    }

    pub fn with_spawner(spawner: Box<dyn AudioProcessSpawner>) -> Self {
        Self {
            spawner,
            child: None,
            active_msg_id: None,
            active_path: None,
            muted: false,
        }
    }

    /// Starts (or replaces) playback for `msg_id` at `path`. Always kills any previous audio
    /// process first. Respects current mute state and degrades silently for audio-less MP4s.
    pub fn play(&mut self, msg_id: impl Into<String>, path: impl Into<PathBuf>) {
        self.kill_child();
        self.active_msg_id = Some(msg_id.into());
        self.active_path = Some(path.into());
        if !self.muted {
            self.spawn_active();
        }
    }

    /// Restarts audio cleanly when the visual frame loop wraps back to frame 0.
    pub fn restart_loop(&mut self) {
        self.kill_child();
        if self.active_path.is_some() && !self.muted {
            self.spawn_active();
        }
    }

    /// Stops and reaps any active audio process and clears the active clip while preserving
    /// the user's mute toggle preference.
    pub fn stop(&mut self) {
        self.kill_child();
        self.active_msg_id = None;
        self.active_path = None;
    }

    /// Updates mute state. Muting kills active audio immediately; unmuting while a video is
    /// playing restarts audio cleanly from the clip path.
    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        if muted {
            self.kill_child();
        } else if self.active_path.is_some() && !self.has_running_child() {
            self.spawn_active();
        }
    }

    pub fn toggle_mute(&mut self) -> bool {
        let next = !self.muted;
        self.set_muted(next);
        next
    }

    pub fn is_muted(&self) -> bool {
        self.muted
    }

    pub fn is_active(&self) -> bool {
        self.active_msg_id.is_some() || self.child.is_some()
    }

    pub fn active_msg_id(&self) -> Option<&str> {
        self.active_msg_id.as_deref()
    }

    /// Polls whether the audio child is still running, reaping and clearing it if it already
    /// exited (for instance, silent/no-audio MP4s where `afplay` exits immediately).
    pub fn has_running_child(&mut self) -> bool {
        let running = self.child.as_mut().map(|c| c.is_running()).unwrap_or(false);
        if !running {
            self.child = None;
        }
        running
    }

    fn spawn_active(&mut self) {
        let Some(path) = self.active_path.as_deref() else {
            return;
        };
        // Non-fatal by design: silent MP4s or unsupported platforms keep visual playback running.
        if let Ok(handle) = self.spawner.spawn(path) {
            self.child = Some(handle);
        } else {
            self.child = None;
        }
    }

    fn kill_child(&mut self) {
        if let Some(mut handle) = self.child.take() {
            handle.kill_and_wait();
        }
    }
}

impl Drop for VideoAudioController {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct MockAudioLog {
        spawned: Vec<PathBuf>,
        live_children: usize,
        killed_count: usize,
        fail_spawns: bool,
        immediate_exit: bool,
    }

    struct MockAudioChild {
        log: Arc<Mutex<MockAudioLog>>,
        alive: bool,
    }

    impl AudioChildHandle for MockAudioChild {
        fn kill_and_wait(&mut self) {
            if self.alive {
                self.alive = false;
                let mut log = self.log.lock().unwrap();
                log.live_children = log.live_children.saturating_sub(1);
                log.killed_count += 1;
            }
        }

        fn is_running(&mut self) -> bool {
            self.alive
        }
    }

    struct MockAudioSpawner {
        log: Arc<Mutex<MockAudioLog>>,
    }

    impl AudioProcessSpawner for MockAudioSpawner {
        fn spawn(&self, path: &Path) -> Result<Box<dyn AudioChildHandle>, String> {
            let mut log = self.log.lock().unwrap();
            log.spawned.push(path.to_path_buf());
            if log.fail_spawns {
                return Err("no audio track in mp4".into());
            }
            let alive = !log.immediate_exit;
            if alive {
                log.live_children += 1;
            }
            Ok(Box::new(MockAudioChild {
                log: Arc::clone(&self.log),
                alive,
            }))
        }
    }

    #[test]
    fn play_pause_switch_and_loop_restart_keep_zero_zombie_children() {
        let log = Arc::new(Mutex::new(MockAudioLog::default()));
        let mut ctrl = VideoAudioController::with_spawner(Box::new(MockAudioSpawner {
            log: Arc::clone(&log),
        }));

        assert!(!ctrl.is_muted());
        assert!(!ctrl.is_active());

        ctrl.play("msg-1", "/tmp/clip-1.mp4");
        assert!(ctrl.is_active());
        assert_eq!(ctrl.active_msg_id(), Some("msg-1"));
        assert!(ctrl.has_running_child());
        assert_eq!(log.lock().unwrap().live_children, 1);

        // Switching to a second video kills the first audio child immediately.
        ctrl.play("msg-2", "/tmp/clip-2.mp4");
        assert_eq!(ctrl.active_msg_id(), Some("msg-2"));
        {
            let guard = log.lock().unwrap();
            assert_eq!(guard.live_children, 1);
            assert_eq!(guard.killed_count, 1);
            assert_eq!(guard.spawned.len(), 2);
        }

        // Frame-0 wrap restarts audio cleanly without leaking the prior child.
        ctrl.restart_loop();
        {
            let guard = log.lock().unwrap();
            assert_eq!(guard.live_children, 1);
            assert_eq!(guard.killed_count, 2);
            assert_eq!(guard.spawned.len(), 3);
        }

        // Pause / stop kills and clears active clip immediately.
        ctrl.stop();
        assert!(!ctrl.is_active());
        assert!(!ctrl.has_running_child());
        {
            let guard = log.lock().unwrap();
            assert_eq!(guard.live_children, 0);
            assert_eq!(guard.killed_count, 3);
        }
    }

    #[test]
    fn mute_kills_active_audio_persists_across_loop_and_unmute_restarts() {
        let log = Arc::new(Mutex::new(MockAudioLog::default()));
        let mut ctrl = VideoAudioController::with_spawner(Box::new(MockAudioSpawner {
            log: Arc::clone(&log),
        }));

        ctrl.play("msg-1", "/tmp/voiced.mp4");
        assert_eq!(log.lock().unwrap().live_children, 1);

        // Muting kills running child immediately while keeping the clip active.
        assert!(ctrl.toggle_mute());
        assert!(ctrl.is_muted());
        assert_eq!(ctrl.active_msg_id(), Some("msg-1"));
        assert_eq!(log.lock().unwrap().live_children, 0);
        assert_eq!(log.lock().unwrap().killed_count, 1);

        // Loop wrap while muted MUST NOT spawn audio.
        ctrl.restart_loop();
        assert_eq!(log.lock().unwrap().spawned.len(), 1);
        assert_eq!(log.lock().unwrap().live_children, 0);

        // Unmuting while still playing restarts audio cleanly.
        assert!(!ctrl.toggle_mute());
        assert!(!ctrl.is_muted());
        assert_eq!(log.lock().unwrap().spawned.len(), 2);
        assert_eq!(log.lock().unwrap().live_children, 1);
    }

    #[test]
    fn drop_kills_running_audio_child_with_zero_zombies() {
        let log = Arc::new(Mutex::new(MockAudioLog::default()));
        {
            let mut ctrl = VideoAudioController::with_spawner(Box::new(MockAudioSpawner {
                log: Arc::clone(&log),
            }));
            ctrl.play("msg-drop", "/tmp/drop-test.mp4");
            assert_eq!(log.lock().unwrap().live_children, 1);
        }
        let guard = log.lock().unwrap();
        assert_eq!(guard.live_children, 0);
        assert_eq!(guard.killed_count, 1);
    }

    #[test]
    fn silent_or_unplayable_mp4_degrades_gracefully_without_blocking_playback() {
        let log = Arc::new(Mutex::new(MockAudioLog {
            fail_spawns: true,
            ..Default::default()
        }));
        let mut ctrl = VideoAudioController::with_spawner(Box::new(MockAudioSpawner {
            log: Arc::clone(&log),
        }));

        // Spawn error (e.g., missing file or unsupported platform): active_msg_id stays set, zero panic.
        ctrl.play("msg-silent-1", "/tmp/no-audio.mp4");
        assert_eq!(ctrl.active_msg_id(), Some("msg-silent-1"));
        assert!(!ctrl.has_running_child());

        // Child that exits immediately (e.g., afplay on silent video-only MP4): reaped cleanly.
        {
            let mut guard = log.lock().unwrap();
            guard.fail_spawns = false;
            guard.immediate_exit = true;
        }
        ctrl.play("msg-silent-2", "/tmp/video-only.mp4");
        assert!(!ctrl.has_running_child());
        assert_eq!(log.lock().unwrap().live_children, 0);
        ctrl.stop();
        assert!(!ctrl.is_active());
    }

    #[test]
    fn frame_interval_matches_clip_duration_and_clamps_safely() {
        assert_eq!(
            inline_video_frame_interval_ms(None, 30),
            DEFAULT_INLINE_VIDEO_FRAME_MS
        );
        assert_eq!(
            inline_video_frame_interval_ms(Some(0), 30),
            DEFAULT_INLINE_VIDEO_FRAME_MS
        );
        assert_eq!(
            inline_video_frame_interval_ms(Some(3), 0),
            DEFAULT_INLINE_VIDEO_FRAME_MS
        );
        assert_eq!(inline_video_frame_interval_ms(Some(3), 30), 100);
        assert_eq!(inline_video_frame_interval_ms(Some(5), 36), 139);
        assert_eq!(
            inline_video_frame_interval_ms(Some(1), 36),
            MIN_INLINE_VIDEO_FRAME_MS
        );
        assert_eq!(
            inline_video_frame_interval_ms(Some(20), 20),
            MAX_INLINE_VIDEO_FRAME_MS
        );
    }
}
