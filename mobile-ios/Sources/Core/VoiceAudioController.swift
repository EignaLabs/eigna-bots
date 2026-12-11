import AVFoundation
import Foundation

@MainActor
@Observable
public final class VoiceAudioController: NSObject {
    public var isRecording = false
    public var isPlaying = false
    public var lastRecordingBase64: String?
    public var statusMessage: String?

    private var recorder: AVAudioRecorder?
    private var player: AVAudioPlayer?
    private var recordingURL: URL?

    public func startRecordingSample() {
        let session = AVAudioSession.sharedInstance()
        do {
            try session.setCategory(
                .playAndRecord,
                mode: .spokenAudio,
                options: [.defaultToSpeaker, .allowBluetoothHFP]
            )
            try session.setActive(true)
            let url = FileManager.default.temporaryDirectory.appendingPathComponent("eigna-voice-\(UUID().uuidString).wav")
            let settings: [String: Any] = [
                AVFormatIDKey: Int(kAudioFormatLinearPCM),
                AVSampleRateKey: 24_000,
                AVNumberOfChannelsKey: 1,
                AVLinearPCMBitDepthKey: 16,
                AVLinearPCMIsFloatKey: false,
                AVLinearPCMIsBigEndianKey: false,
            ]
            let rec = try AVAudioRecorder(url: url, settings: settings)
            rec.prepareToRecord()
            rec.record()
            self.recorder = rec
            self.recordingURL = url
            self.isRecording = true
            self.statusMessage = "Recording studio sample..."
        } catch {
            self.statusMessage = "Microphone unavailable: \(error.localizedDescription)"
        }
    }

    public func stopRecordingSample() -> String? {
        recorder?.stop()
        recorder = nil
        isRecording = false
        guard let url = recordingURL, let data = try? Data(contentsOf: url) else {
            statusMessage = "No audio captured."
            return nil
        }
        try? FileManager.default.removeItem(at: url)
        recordingURL = nil
        let b64 = data.base64EncodedString()
        lastRecordingBase64 = b64
        statusMessage = "Captured \(max(1, data.count / 1024)) KB audio sample."
        return b64
    }

    public func playBase64Audio(_ base64: String) {
        let cleaned = base64.components(separatedBy: "base64,").last?.trimmingCharacters(in: .whitespacesAndNewlines) ?? base64.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let data = Data(base64Encoded: cleaned), !data.isEmpty else {
            statusMessage = "Audio payload was empty."
            return
        }
        do {
            let session = AVAudioSession.sharedInstance()
            try session.setCategory(
                .playAndRecord,
                mode: .spokenAudio,
                options: [.defaultToSpeaker, .allowBluetoothHFP]
            )
            try session.setActive(true)
            let audioPlayer = try AVAudioPlayer(data: data)
            audioPlayer.prepareToPlay()
            audioPlayer.play()
            self.player = audioPlayer
            self.isPlaying = true
            self.statusMessage = "Playing Bot voice..."
        } catch {
            statusMessage = "Playback failed: \(error.localizedDescription)"
        }
    }

    public func stopPlayback() {
        player?.stop()
        player = nil
        isPlaying = false
    }
}
