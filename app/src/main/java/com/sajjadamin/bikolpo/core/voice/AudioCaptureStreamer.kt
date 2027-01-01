package com.sajjadamin.bikolpo.core.voice

import android.annotation.SuppressLint
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import android.media.audiofx.AcousticEchoCanceler
import android.media.audiofx.AudioEffect
import android.media.audiofx.AutomaticGainControl
import android.media.audiofx.NoiseSuppressor
import com.sajjadamin.bikolpo.core.prefs.VoiceIsolationMode
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withContext
import kotlin.math.sqrt

class AudioCaptureStreamer {
    private val _amplitude = MutableStateFlow(0f)
    val amplitude: StateFlow<Float> = _amplitude.asStateFlow()

    companion object {
        const val SAMPLE_RATE = 16_000
        const val CHUNK_SAMPLES = 1024 // 64 ms at 16 kHz
    }

    @SuppressLint("MissingPermission")
    suspend fun stream(
        isolationMode: VoiceIsolationMode = VoiceIsolationMode.BALANCED,
        onChunk: suspend (FloatArray, Int) -> Unit
    ) = withContext(Dispatchers.IO) {
        val minBufBytes = AudioRecord.getMinBufferSize(
            SAMPLE_RATE,
            AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_FLOAT
        ).coerceAtLeast(CHUNK_SAMPLES * 4)

        val bufferBytes = maxOf(minBufBytes, CHUNK_SAMPLES * 4 * 4)

        val recorder = createRecorder(bufferBytes)
            ?: throw IllegalStateException("Microphone unavailable")

        val attachedEffects = attachAudioEffects(recorder.audioSessionId, isolationMode)
        val pcmBuffer = FloatArray(CHUNK_SAMPLES)
        try {
            recorder.startRecording()
            if (recorder.recordingState != AudioRecord.RECORDSTATE_RECORDING) {
                throw IllegalStateException("Microphone failed to start")
            }

            while (isActive) {
                val read = recorder.read(pcmBuffer, 0, CHUNK_SAMPLES, AudioRecord.READ_BLOCKING)
                if (read > 0) {
                    _amplitude.value = computeNormalizedAmplitude(pcmBuffer, read)
                    onChunk(pcmBuffer, read)
                } else if (read < 0) {
                    break
                }
            }
        } finally {
            _amplitude.value = 0f
            try {
                if (recorder.recordingState == AudioRecord.RECORDSTATE_RECORDING) {
                    recorder.stop()
                }
            } catch (_: Exception) {
            }
            for (effect in attachedEffects) {
                runCatching { effect.release() }
            }
            try {
                recorder.release()
            } catch (_: Exception) {
            }
        }
    }

    private fun attachAudioEffects(
        sessionId: Int,
        mode: VoiceIsolationMode
    ): List<AudioEffect> {
        if (mode == VoiceIsolationMode.OFF) return emptyList()
        val effects = ArrayList<AudioEffect>(3)

        // Disable AGC so pauses do not amplify distant room noise.
        runCatching {
            if (AutomaticGainControl.isAvailable()) {
                AutomaticGainControl.create(sessionId)?.let { agc ->
                    agc.enabled = false
                    effects.add(agc)
                }
            }
        }

        // Attach AEC to cancel phone speaker bleed in both Balanced and Strong modes.
        runCatching {
            if (AcousticEchoCanceler.isAvailable()) {
                AcousticEchoCanceler.create(sessionId)?.let { aec ->
                    aec.enabled = true
                    effects.add(aec)
                }
            }
        }

        // Attach hardware NS only in Strong mode; Balanced stays whisper-safe.
        if (mode == VoiceIsolationMode.STRONG) {
            runCatching {
                if (NoiseSuppressor.isAvailable()) {
                    NoiseSuppressor.create(sessionId)?.let { ns ->
                        ns.enabled = true
                        effects.add(ns)
                    }
                }
            }
        }

        return effects
    }

    private fun computeNormalizedAmplitude(pcm: FloatArray, len: Int): Float {
        if (len <= 0) return 0f
        var sumSq = 0.0
        for (i in 0 until len) {
            val s = pcm[i].toDouble()
            sumSq += s * s
        }
        val rms = sqrt(sumSq / len)
        // Scale conversational speech RMS (~0.01..0.25) smoothly into 0f..1f.
        return ((rms - 0.008) / 0.16).toFloat().coerceIn(0f, 1f)
    }

    @SuppressLint("MissingPermission")
    private fun createRecorder(bufferBytes: Int): AudioRecord? {
        val sources = intArrayOf(
            MediaRecorder.AudioSource.VOICE_RECOGNITION,
            MediaRecorder.AudioSource.MIC
        )
        for (source in sources) {
            val candidate = try {
                AudioRecord.Builder()
                    .setAudioSource(source)
                    .setAudioFormat(
                        AudioFormat.Builder()
                            .setEncoding(AudioFormat.ENCODING_PCM_FLOAT)
                            .setSampleRate(SAMPLE_RATE)
                            .setChannelMask(AudioFormat.CHANNEL_IN_MONO)
                            .build()
                    )
                    .setBufferSizeInBytes(bufferBytes)
                    .build()
            } catch (_: Exception) {
                null
            }

            if (candidate != null && candidate.state == AudioRecord.STATE_INITIALIZED) {
                return candidate
            }
            candidate?.release()
        }
        return null
    }
}
