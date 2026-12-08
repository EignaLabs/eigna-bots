/**
 * Explicit 3-state voice playback controller (`idle` -> `loading` -> `playing`) with
 * an in-memory per-`voiceId` preview audio cache so repeated Voice previews play instantly
 * with zero repeat GPU synthesis wait.
 *
 * ponytail: Uses standard HTMLAudioElement when running in Web/Safari and a safe timed
 * playback state adapter on native iOS/Android to avoid adding native audio pod bloat.
 * Upgrade path: swap `createPlatformAudioPlayer()` with `expo-audio` native module.
 */

export type VoicePlaybackPhase = "idle" | "loading" | "playing";

export interface CachedVoiceClip {
  audioB64: string;
  mimeType: string;
}

export interface VoicePlaybackSnapshot {
  phase: VoicePlaybackPhase;
  targetId: string | null;
  error: string | null;
}

export interface AudioPlayHandle {
  stop: () => void;
}

export interface AudioPlayerAdapter {
  play: (
    clip: CachedVoiceClip,
    callbacks: {
      onStart: () => void;
      onEnd: () => void;
      onError: (message: string) => void;
    }
  ) => AudioPlayHandle;
}

export function voicePreviewTargetId(voiceId: string): string {
  return `voice:${voiceId.trim()}`;
}

export function messageVoiceTargetId(messageId: string): string {
  return `msg:${messageId.trim()}`;
}

export function createPlatformAudioPlayer(): AudioPlayerAdapter {
  return {
    play(clip, callbacks) {
      const dataUri = clip.audioB64.startsWith("data:")
        ? clip.audioB64
        : `data:${clip.mimeType || "audio/wav"};base64,${clip.audioB64}`;

      if (typeof globalThis.Audio === "function") {
        let stopped = false;
        let started = false;
        const audio = new globalThis.Audio(dataUri);
        const markStart = () => {
          if (stopped || started) return;
          started = true;
          callbacks.onStart();
        };
        audio.onplaying = markStart;
        audio.onended = () => {
          if (!stopped) callbacks.onEnd();
        };
        audio.onerror = () => {
          if (!stopped) callbacks.onError("Could not play synthesized audio.");
        };
        try {
          const playPromise = audio.play();
          if (playPromise && typeof playPromise.then === "function") {
            playPromise.then(markStart).catch(() => {
              if (!stopped) {
                callbacks.onError("Audio playback was blocked or unavailable.");
              }
            });
          } else {
            markStart();
          }
        } catch {
          if (!stopped) callbacks.onError("Could not start audio playback.");
        }
        return {
          stop: () => {
            stopped = true;
            try {
              audio.pause();
              audio.currentTime = 0;
            } catch {
              // Ignore teardown errors.
            }
          },
        };
      }

      // Native RN fallback without native audio pods: estimate WAV playback duration
      // from base64 payload size so the 3-state Stop indicator reflects live playback cleanly.
      let stopped = false;
      const estimatedBytes = Math.max(0, Math.floor((clip.audioB64.length * 3) / 4));
      const estimatedMs = Math.max(1800, Math.min(12000, Math.round((estimatedBytes / 32000) * 1000)));
      const startTimer = setTimeout(() => {
        if (!stopped) callbacks.onStart();
      }, 0);
      const endTimer = setTimeout(() => {
        if (!stopped) callbacks.onEnd();
      }, estimatedMs);
      return {
        stop: () => {
          stopped = true;
          clearTimeout(startTimer);
          clearTimeout(endTimer);
        },
      };
    },
  };
}

export class VoicePlaybackController {
  private readonly previewCache = new Map<string, CachedVoiceClip>();
  private readonly messageCache = new Map<string, CachedVoiceClip>();
  private readonly listeners = new Set<(snap: VoicePlaybackSnapshot) => void>();
  private readonly player: AudioPlayerAdapter;
  private activeHandle: AudioPlayHandle | null = null;
  private runSeq = 0;
  private snapshot: VoicePlaybackSnapshot = {
    phase: "idle",
    targetId: null,
    error: null,
  };

  constructor(player: AudioPlayerAdapter = createPlatformAudioPlayer()) {
    this.player = player;
  }

  getSnapshot(): VoicePlaybackSnapshot {
    return this.snapshot;
  }

  getPhaseFor(targetId: string): VoicePlaybackPhase {
    return this.snapshot.targetId === targetId ? this.snapshot.phase : "idle";
  }

  hasCachedPreview(voiceId: string): boolean {
    return this.previewCache.has(voiceId.trim());
  }

  subscribe(listener: (snap: VoicePlaybackSnapshot) => void): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  private emit(next: VoicePlaybackSnapshot): void {
    this.snapshot = next;
    for (const listener of this.listeners) {
      listener(next);
    }
  }

  stop(): void {
    this.runSeq += 1;
    if (this.activeHandle) {
      this.activeHandle.stop();
      this.activeHandle = null;
    }
    if (this.snapshot.phase !== "idle" || this.snapshot.targetId !== null) {
      this.emit({ phase: "idle", targetId: null, error: null });
    }
  }

  clearCaches(): void {
    this.stop();
    this.previewCache.clear();
    this.messageCache.clear();
  }

  /**
   * Plays an already-synthesized audio clip (for example directly returned by a Duplex Voice turn).
   */
  playClip(targetId: string, clip: CachedVoiceClip): void {
    this.stop();
    const seq = this.runSeq;
    if (!clip.audioB64.trim()) return;
    this.startPlayer(seq, targetId, clip);
  }

  /**
   * Plays a voice preview with explicit 3-state transitions (`idle` -> `loading` -> `playing`)
   * and per-`voiceId` preview caching so subsequent taps play immediately with zero GPU wait.
   */
  async toggleVoicePreview(
    voiceId: string,
    fetchSpeech: () => Promise<CachedVoiceClip>
  ): Promise<void> {
    const cleanId = voiceId.trim();
    const targetId = voicePreviewTargetId(cleanId);
    if (this.snapshot.targetId === targetId && this.snapshot.phase !== "idle") {
      this.stop();
      return;
    }

    this.stop();
    const seq = this.runSeq;

    const cached = this.previewCache.get(cleanId);
    if (cached) {
      this.startPlayer(seq, targetId, cached);
      return;
    }

    this.emit({ phase: "loading", targetId, error: null });
    try {
      const clip = await fetchSpeech();
      if (this.runSeq !== seq) return;
      this.previewCache.set(cleanId, clip);
      this.startPlayer(seq, targetId, clip);
    } catch (err) {
      if (this.runSeq !== seq) return;
      this.emit({
        phase: "idle",
        targetId: null,
        error: err instanceof Error ? err.message : "Could not preview voice.",
      });
    }
  }

  /**
   * Synthesizes and plays a single chat message with explicit 3-state UI (`Play voice` -> `Loading...` -> `Stop`)
   * and caching keyed by `(voiceId, messageId)`.
   */
  async toggleMessageSpeech(
    messageId: string,
    voiceId: string,
    fetchSpeech: () => Promise<CachedVoiceClip>
  ): Promise<void> {
    const targetId = messageVoiceTargetId(messageId);
    if (this.snapshot.targetId === targetId && this.snapshot.phase !== "idle") {
      this.stop();
      return;
    }

    this.stop();
    const seq = this.runSeq;
    const cacheKey = `${voiceId.trim()}:${messageId.trim()}`;
    const cached = this.messageCache.get(cacheKey);
    if (cached) {
      this.startPlayer(seq, targetId, cached);
      return;
    }

    this.emit({ phase: "loading", targetId, error: null });
    try {
      const clip = await fetchSpeech();
      if (this.runSeq !== seq) return;
      this.messageCache.set(cacheKey, clip);
      this.startPlayer(seq, targetId, clip);
    } catch (err) {
      if (this.runSeq !== seq) return;
      this.emit({
        phase: "idle",
        targetId: null,
        error: err instanceof Error ? err.message : "Could not synthesize speech.",
      });
    }
  }

  private startPlayer(seq: number, targetId: string, clip: CachedVoiceClip): void {
    this.activeHandle = this.player.play(clip, {
      onStart: () => {
        if (this.runSeq !== seq) return;
        this.emit({ phase: "playing", targetId, error: null });
      },
      onEnd: () => {
        if (this.runSeq !== seq) return;
        this.activeHandle = null;
        this.emit({ phase: "idle", targetId: null, error: null });
      },
      onError: (message) => {
        if (this.runSeq !== seq) return;
        this.activeHandle = null;
        this.emit({ phase: "idle", targetId: null, error: message });
      },
    });
  }
}
