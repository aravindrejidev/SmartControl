package app.smartcontrol.mobile

import android.app.Application
import android.content.Context
import androidx.lifecycle.AndroidViewModel
import app.smartcontrol.mobile.data.DeviceIdentity
import app.smartcontrol.mobile.data.EngineClient
import uniffi.sc_ffi.MediaAction

class MainViewModel(application: Application) : AndroidViewModel(application) {

    private val prefs = application.getSharedPreferences("smart_control", Context.MODE_PRIVATE)
    private val engine = EngineClient(application, DeviceIdentity.peer(application))

    val connection = engine.state
    val tv = engine.tv
    val notice = engine.notice

    /** Last TV the user connected to, to pre-fill the form. */
    val savedHost: String = prefs.getString(KEY_HOST, "") ?: ""
    val savedPort: Int = prefs.getInt(KEY_PORT, DEFAULT_PORT)

    fun connect(host: String, port: Int) {
        val cleanHost = host.trim()
        prefs.edit().putString(KEY_HOST, cleanHost).putInt(KEY_PORT, port).apply()
        engine.connect(cleanHost, port)
    }

    fun disconnect() = engine.disconnect()

    fun media(sessionId: String?, action: MediaAction) = engine.media(sessionId, action)

    fun seekTo(sessionId: String?, positionMs: Long) =
        engine.media(sessionId, MediaAction.SeekTo(positionMs.coerceAtLeast(0).toULong()))

    fun setVolume(level: Int) = engine.setVolume(level)

    fun clearNotice() = engine.clearNotice()

    override fun onCleared() {
        engine.close()
    }

    companion object {
        const val DEFAULT_PORT = 48210
        private const val KEY_HOST = "last_host"
        private const val KEY_PORT = "last_port"
    }
}
