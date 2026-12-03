package app.smartcontrol.tv

import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioManager
import android.media.session.MediaController
import android.media.session.MediaSessionManager
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import androidx.core.content.ContextCompat
import uniffi.sc_ffi.Agent
import uniffi.sc_ffi.CapabilitiesInfo
import uniffi.sc_ffi.CommandStatus
import uniffi.sc_ffi.MediaAction
import uniffi.sc_ffi.MediaActionKind
import uniffi.sc_ffi.MediaSessionInfo
import uniffi.sc_ffi.PlaybackState
import uniffi.sc_ffi.VolumeAction
import uniffi.sc_ffi.VolumeInfo
import android.media.MediaMetadata as AndroidMediaMetadata
import android.media.session.PlaybackState as AndroidPlaybackState

/**
 * Watches what is playing on the TV and tells the Rust agent, and carries out media and volume
 * commands from the phone.
 *
 * Needs notification access (see [MediaListenerService]). Until the user grants it, the agent
 * reports `media_sessions = false` and commands answer "permission missing".
 */
class MediaTracker(private val context: Context) {

    private class Tracked(
        val id: String,
        val controller: MediaController,
        val callback: MediaController.Callback,
    )

    private val main = Handler(Looper.getMainLooper())
    private val sessionManager: MediaSessionManager =
        context.getSystemService(MediaSessionManager::class.java)
    private val audio: AudioManager = context.getSystemService(AudioManager::class.java)
    private val listenerComponent = ComponentName(context, MediaListenerService::class.java)

    private val lock = Any()
    private val tracked = LinkedHashMap<String, Tracked>()
    private var order: List<String> = emptyList()
    private var primaryId: String? = null

    @Volatile
    private var agent: Agent? = null
    private var running = false
    private var listening = false
    private var accessKnown = false
    private var accessGranted = false
    private var lastVolume: VolumeInfo? = null

    private val sessionsListener =
        MediaSessionManager.OnActiveSessionsChangedListener { controllers ->
            onSessionsChanged(controllers.orEmpty())
        }

    private val volumeReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            publishVolumeIfChanged()
        }
    }

    private val ticker = object : Runnable {
        override fun run() {
            if (!running) return
            tick()
            main.postDelayed(this, TICK_MS)
        }
    }

    fun attach(agent: Agent) {
        this.agent = agent
    }

    fun start() {
        if (running) return
        running = true
        val filter = IntentFilter().apply {
            addAction(ACTION_VOLUME_CHANGED)
            addAction(ACTION_MUTE_CHANGED)
        }
        ContextCompat.registerReceiver(
            context,
            volumeReceiver,
            filter,
            ContextCompat.RECEIVER_NOT_EXPORTED,
        )
        main.post(ticker)
    }

    fun stop() {
        running = false
        main.removeCallbacks(ticker)
        runCatching { context.unregisterReceiver(volumeReceiver) }
        stopListening()
    }

    // ---- periodic work (main thread) ------------------------------------------------------

    private fun tick() {
        val granted = hasNotificationAccess(context)
        if (!accessKnown || granted != accessGranted) {
            accessKnown = true
            accessGranted = granted
            agent?.updateCapabilities(
                CapabilitiesInfo(
                    mediaSessions = granted,
                    activeApp = false,
                    keyInjection = false,
                    textInput = false,
                    appLaunch = false,
                    artwork = false,
                )
            )
            AgentStatus.update { it.copy(mediaAccess = granted) }
        }
        if (granted && !listening) startListening()
        if (!granted && listening) stopListening()

        syncPositions()
        publishVolumeIfChanged()
    }

    private fun startListening() {
        try {
            sessionManager.addOnActiveSessionsChangedListener(sessionsListener, listenerComponent, main)
            listening = true
            onSessionsChanged(sessionManager.getActiveSessions(listenerComponent))
        } catch (e: SecurityException) {
            listening = false
        }
    }

    private fun stopListening() {
        if (listening) {
            runCatching { sessionManager.removeOnActiveSessionsChangedListener(sessionsListener) }
            listening = false
        }
        val all = synchronized(lock) {
            val copy = tracked.values.toList()
            tracked.clear()
            order = emptyList()
            primaryId = null
            copy
        }
        all.forEach {
            runCatching { it.controller.unregisterCallback(it.callback) }
            agent?.removeMediaSession(it.id)
        }
        if (all.isNotEmpty()) agent?.setPrimarySession(null)
    }

    // ---- sessions -------------------------------------------------------------------------

    private fun onSessionsChanged(controllers: List<MediaController>) {
        val gone = synchronized(lock) {
            val seen = LinkedHashSet<String>()
            for (controller in controllers) {
                val id = sessionId(controller)
                seen.add(id)
                if (id !in tracked) {
                    val callback = callbackFor(id)
                    controller.registerCallback(callback, main)
                    tracked[id] = Tracked(id, controller, callback)
                }
            }
            order = seen.toList()
            val removed = tracked.values.filter { it.id !in seen }
            removed.forEach { tracked.remove(it.id) }
            removed
        }
        gone.forEach {
            runCatching { it.controller.unregisterCallback(it.callback) }
            agent?.removeMediaSession(it.id)
        }
        synchronized(lock) { tracked.values.toList() }.forEach { publish(it) }
        publishPrimary()
    }

    private fun callbackFor(id: String) = object : MediaController.Callback() {
        override fun onPlaybackStateChanged(state: AndroidPlaybackState?) {
            publishById(id)
        }

        override fun onMetadataChanged(metadata: AndroidMediaMetadata?) {
            publishById(id)
        }

        override fun onSessionDestroyed() {
            runCatching { onSessionsChanged(sessionManager.getActiveSessions(listenerComponent)) }
        }
    }

    private fun publishById(id: String) {
        val entry = synchronized(lock) { tracked[id] } ?: return
        publish(entry)
        publishPrimary()
    }

    private fun publish(entry: Tracked) {
        agent?.updateMediaSession(buildInfo(entry))
    }

    private fun publishPrimary() {
        val chosen = synchronized(lock) {
            order.firstOrNull { id ->
                tracked[id]?.controller?.playbackState?.state == AndroidPlaybackState.STATE_PLAYING
            } ?: order.firstOrNull()
        }
        val changed = synchronized(lock) {
            if (chosen == primaryId) false else {
                primaryId = chosen
                true
            }
        }
        if (changed) agent?.setPrimarySession(chosen)
    }

    private fun syncPositions() {
        val playing = synchronized(lock) { tracked.values.toList() }
            .filter { it.controller.playbackState?.state == AndroidPlaybackState.STATE_PLAYING }
        for (entry in playing) {
            val state = entry.controller.playbackState
            agent?.syncPosition(
                entry.id,
                currentPosition(state).toULong(),
                state?.playbackSpeed ?: 1f,
            )
        }
    }

    private fun buildInfo(entry: Tracked): MediaSessionInfo {
        val controller = entry.controller
        val state = controller.playbackState
        val metadata = controller.metadata

        val playback = when (state?.state) {
            AndroidPlaybackState.STATE_PLAYING,
            AndroidPlaybackState.STATE_FAST_FORWARDING,
            AndroidPlaybackState.STATE_REWINDING -> PlaybackState.PLAYING
            AndroidPlaybackState.STATE_PAUSED -> PlaybackState.PAUSED
            AndroidPlaybackState.STATE_BUFFERING,
            AndroidPlaybackState.STATE_CONNECTING,
            AndroidPlaybackState.STATE_SKIPPING_TO_NEXT,
            AndroidPlaybackState.STATE_SKIPPING_TO_PREVIOUS,
            AndroidPlaybackState.STATE_SKIPPING_TO_QUEUE_ITEM -> PlaybackState.BUFFERING
            AndroidPlaybackState.STATE_ERROR -> PlaybackState.ERROR
            else -> PlaybackState.STOPPED
        }
        val speed = if (playback == PlaybackState.PLAYING) (state?.playbackSpeed ?: 1f) else 0f

        val duration = metadata?.getLong(AndroidMediaMetadata.METADATA_KEY_DURATION)
            ?.takeIf { it > 0 }
        val actions = state?.actions ?: 0L

        val supported = buildList {
            if (actions and (AndroidPlaybackState.ACTION_PLAY or AndroidPlaybackState.ACTION_PLAY_PAUSE) != 0L) add(MediaActionKind.PLAY)
            if (actions and (AndroidPlaybackState.ACTION_PAUSE or AndroidPlaybackState.ACTION_PLAY_PAUSE) != 0L) add(MediaActionKind.PAUSE)
            if (actions and AndroidPlaybackState.ACTION_STOP != 0L) add(MediaActionKind.STOP)
            if (actions and AndroidPlaybackState.ACTION_SKIP_TO_NEXT != 0L) add(MediaActionKind.NEXT)
            if (actions and AndroidPlaybackState.ACTION_SKIP_TO_PREVIOUS != 0L) add(MediaActionKind.PREVIOUS)
            if (actions and AndroidPlaybackState.ACTION_SEEK_TO != 0L) add(MediaActionKind.SEEK)
        }

        return MediaSessionInfo(
            id = entry.id,
            packageName = controller.packageName,
            appLabel = appLabel(controller.packageName),
            playback = playback,
            title = text(metadata, AndroidMediaMetadata.METADATA_KEY_DISPLAY_TITLE, AndroidMediaMetadata.METADATA_KEY_TITLE),
            artist = text(metadata, AndroidMediaMetadata.METADATA_KEY_ARTIST, AndroidMediaMetadata.METADATA_KEY_ALBUM_ARTIST, AndroidMediaMetadata.METADATA_KEY_DISPLAY_SUBTITLE),
            album = text(metadata, AndroidMediaMetadata.METADATA_KEY_ALBUM),
            durationMs = duration?.toULong(),
            positionMs = currentPosition(state).toULong(),
            speed = speed,
            supported = supported,
        )
    }

    private fun text(metadata: AndroidMediaMetadata?, vararg keys: String): String? {
        if (metadata == null) return null
        for (key in keys) {
            val value = metadata.getString(key)
            if (!value.isNullOrBlank()) return value
        }
        return null
    }

    private fun appLabel(packageName: String): String = try {
        val info = context.packageManager.getApplicationInfo(packageName, 0)
        context.packageManager.getApplicationLabel(info).toString()
    } catch (e: Exception) {
        packageName
    }

    private fun sessionId(controller: MediaController): String =
        "${controller.packageName}#${Integer.toHexString(controller.sessionToken.hashCode())}"

    /** The position right now: the reported one plus the time that passed since it was reported. */
    private fun currentPosition(state: AndroidPlaybackState?): Long {
        if (state == null) return 0L
        val base = state.position.coerceAtLeast(0L)
        if (state.state != AndroidPlaybackState.STATE_PLAYING) return base
        val updatedAt = state.lastPositionUpdateTime
        if (updatedAt <= 0L) return base
        val elapsed = SystemClock.elapsedRealtime() - updatedAt
        return if (elapsed > 0) base + (elapsed * state.playbackSpeed).toLong() else base
    }

    // ---- volume ---------------------------------------------------------------------------

    private fun readVolume() = VolumeInfo(
        level = audio.getStreamVolume(AudioManager.STREAM_MUSIC).coerceAtLeast(0).toUShort(),
        max = audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC).coerceAtLeast(0).toUShort(),
        muted = audio.isStreamMute(AudioManager.STREAM_MUSIC),
        fixed = audio.isVolumeFixed,
    )

    private fun publishVolumeIfChanged() {
        val volume = readVolume()
        if (volume != lastVolume) {
            lastVolume = volume
            agent?.updateVolume(volume)
        }
    }

    // ---- commands (called from a worker thread) -------------------------------------------

    fun execute(sessionId: String?, action: MediaAction): CommandStatus {
        if (!hasNotificationAccess(context)) {
            return CommandStatus.PermissionMissing("notification_access")
        }
        val controller = synchronized(lock) {
            (sessionId?.let { tracked[it] } ?: primaryId?.let { tracked[it] })?.controller
        } ?: return CommandStatus.NoActiveSession

        return try {
            val controls = controller.transportControls
            when (action) {
                is MediaAction.Play -> controls.play()
                is MediaAction.Pause -> controls.pause()
                is MediaAction.TogglePlayPause ->
                    if (controller.playbackState?.state == AndroidPlaybackState.STATE_PLAYING) controls.pause() else controls.play()
                is MediaAction.Stop -> controls.stop()
                is MediaAction.Next -> controls.skipToNext()
                is MediaAction.Previous -> controls.skipToPrevious()
                is MediaAction.SeekTo -> controls.seekTo(action.positionMs.toLong())
                is MediaAction.SeekBy -> {
                    val target = currentPosition(controller.playbackState) + action.deltaMs
                    controls.seekTo(target.coerceAtLeast(0L))
                }
            }
            CommandStatus.Ok
        } catch (e: Exception) {
            CommandStatus.Failed(e.message ?: "media command failed")
        }
    }

    fun executeVolume(action: VolumeAction): CommandStatus {
        if (audio.isVolumeFixed) return CommandStatus.Unsupported
        return try {
            val stream = AudioManager.STREAM_MUSIC
            when (action) {
                is VolumeAction.Up -> audio.adjustStreamVolume(stream, AudioManager.ADJUST_RAISE, 0)
                is VolumeAction.Down -> audio.adjustStreamVolume(stream, AudioManager.ADJUST_LOWER, 0)
                is VolumeAction.Set -> {
                    val max = audio.getStreamMaxVolume(stream)
                    audio.setStreamVolume(stream, action.level.toInt().coerceIn(0, max), 0)
                }
                is VolumeAction.SetMute -> audio.adjustStreamVolume(
                    stream,
                    if (action.muted) AudioManager.ADJUST_MUTE else AudioManager.ADJUST_UNMUTE,
                    0,
                )
                is VolumeAction.ToggleMute ->
                    audio.adjustStreamVolume(stream, AudioManager.ADJUST_TOGGLE_MUTE, 0)
            }
            // The change shows up through the broadcast; refresh now as well in case it does not.
            main.post { publishVolumeIfChanged() }
            CommandStatus.Ok
        } catch (e: Exception) {
            CommandStatus.Failed(e.message ?: "volume command failed")
        }
    }

    private companion object {
        const val TICK_MS = 5_000L
        const val ACTION_VOLUME_CHANGED = "android.media.VOLUME_CHANGED_ACTION"
        const val ACTION_MUTE_CHANGED = "android.media.STREAM_MUTE_CHANGED_ACTION"
    }
}
