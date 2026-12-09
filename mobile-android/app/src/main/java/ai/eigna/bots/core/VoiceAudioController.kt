package ai.eigna.bots.core

import android.annotation.SuppressLint
import android.content.Context
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaPlayer
import android.media.MediaRecorder
import android.util.Base64
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withContext
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Pure native Android audio capture (`AudioRecord` -> 16 kHz mono 16-bit WAV Base64) and
 * playback (`MediaPlayer`) supporting Duplex Voice (`kata-voice-duplex-v1`) and Voice Cloning.
 */
class VoiceAudioController(private val context: Context) {
    private val recording = AtomicBoolean(false)
    private var mediaPlayer: MediaPlayer? = null
    private var pcmBuffer = ByteArrayOutputStream()

    val isRecording: Boolean
        get() = recording.get()

    @SuppressLint("MissingPermission")
    suspend fun recordSample(maxDurationMs: Long = 10_000L): String = withContext(Dispatchers.IO) {
        val sampleRate = 16_000
        val channelConfig = AudioFormat.CHANNEL_IN_MONO
        val encoding = AudioFormat.ENCODING_PCM_16BIT
        val minBuf = AudioRecord.getMinBufferSize(sampleRate, channelConfig, encoding).coerceAtLeast(4096)
        val recorder = AudioRecord(
            MediaRecorder.AudioSource.MIC,
            sampleRate,
            channelConfig,
            encoding,
            minBuf * 2,
        )
        pcmBuffer = ByteArrayOutputStream()
        recording.set(true)
        val startMs = System.currentTimeMillis()
        try {
            recorder.startRecording()
            val chunk = ByteArray(minBuf)
            while (isActive && recording.get() && (System.currentTimeMillis() - startMs) < maxDurationMs) {
                val read = recorder.read(chunk, 0, chunk.size)
                if (read > 0) {
                    pcmBuffer.write(chunk, 0, read)
                }
            }
        } finally {
            recording.set(false)
            runCatching { recorder.stop() }
            runCatching { recorder.release() }
        }
        val wavBytes = pcm16ToWav(pcmBuffer.toByteArray(), sampleRate = sampleRate, channels = 1)
        Base64.encodeToString(wavBytes, Base64.NO_WRAP)
    }

    fun stopRecording() {
        recording.set(false)
    }

    fun playBase64Audio(audioB64: String, mimeType: String = "audio/wav", onCompleted: () -> Unit = {}) {
        stopPlayback()
        val clean = audioB64.substringAfter("base64,", audioB64).trim()
        if (clean.isEmpty()) {
            onCompleted()
            return
        }
        val bytes = runCatching { Base64.decode(clean, Base64.DEFAULT) }.getOrNull() ?: run {
            onCompleted()
            return
        }
        val ext = if (mimeType.contains("mpeg") || mimeType.contains("mp3")) "mp3" else "wav"
        val file = File(context.cacheDir, "eigna_voice_${System.currentTimeMillis()}.$ext")
        FileOutputStream(file).use { it.write(bytes) }

        val player = MediaPlayer()
        mediaPlayer = player
        runCatching {
            player.setDataSource(file.absolutePath)
            player.setOnCompletionListener {
                stopPlayback()
                file.delete()
                onCompleted()
            }
            player.setOnErrorListener { _, _, _ ->
                stopPlayback()
                file.delete()
                onCompleted()
                true
            }
            player.prepare()
            player.start()
        }.onFailure {
            stopPlayback()
            file.delete()
            onCompleted()
        }
    }

    fun stopPlayback() {
        mediaPlayer?.let { mp ->
            runCatching { if (mp.isPlaying) mp.stop() }
            runCatching { mp.release() }
        }
        mediaPlayer = null
    }

    companion object {
        fun pcm16ToWav(pcmData: ByteArray, sampleRate: Int = 16_000, channels: Int = 1): ByteArray {
            val bitsPerSample = 16
            val byteRate = sampleRate * channels * bitsPerSample / 8
            val blockAlign = channels * bitsPerSample / 8
            val totalDataLen = pcmData.size + 36
            val header = ByteBuffer.allocate(44).order(ByteOrder.LITTLE_ENDIAN).apply {
                put("RIFF".toByteArray(Charsets.US_ASCII))
                putInt(totalDataLen)
                put("WAVE".toByteArray(Charsets.US_ASCII))
                put("fmt ".toByteArray(Charsets.US_ASCII))
                putInt(16)
                putShort(1) // PCM
                putShort(channels.toShort())
                putInt(sampleRate)
                putInt(byteRate)
                putShort(blockAlign.toShort())
                putShort(bitsPerSample.toShort())
                put("data".toByteArray(Charsets.US_ASCII))
                putInt(pcmData.size)
            }.array()
            return header + pcmData
        }
    }
}
