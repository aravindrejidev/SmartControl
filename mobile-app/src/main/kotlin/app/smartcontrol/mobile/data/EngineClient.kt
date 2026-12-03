package app.smartcontrol.mobile.data

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import uniffi.sc_ffi.CommandStatus
import uniffi.sc_ffi.ConnectionState
import uniffi.sc_ffi.Controller
import uniffi.sc_ffi.ControllerListener
import uniffi.sc_ffi.DisconnectReason
import uniffi.sc_ffi.MediaAction
import uniffi.sc_ffi.Peer
import uniffi.sc_ffi.TvStateInfo
import uniffi.sc_ffi.VolumeAction

/**
 * Thin Kotlin wrapper around the Rust [Controller].
 *
 * The Rust side calls the listener methods from its own threads, so they only publish into
 * StateFlows and return.
 */
class EngineClient(context: Context, device: Peer) : ControllerListener {

    private val _state = MutableStateFlow<ConnectionState>(
        ConnectionState.Disconnected(DisconnectReason.Initial)
    )
    val state: StateFlow<ConnectionState> = _state.asStateFlow()

    /** Everything known about the TV; null while not connected. */
    private val _tv = MutableStateFlow<TvStateInfo?>(null)
    val tv: StateFlow<TvStateInfo?> = _tv.asStateFlow()

    /** The last command failure reported by the TV, until the UI clears it. */
    private val _notice = MutableStateFlow<CommandStatus?>(null)
    val notice: StateFlow<CommandStatus?> = _notice.asStateFlow()

    private val controller = Controller(device, this)

    private val connectivity: ConnectivityManager =
        context.applicationContext.getSystemService(ConnectivityManager::class.java)

    private val networkCallback = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) {
            // Wi-Fi came back or changed: let the engine retry right away.
            controller.networkChanged()
        }
    }

    init {
        connectivity.registerDefaultNetworkCallback(networkCallback)
    }

    override fun onConnectionState(state: ConnectionState) {
        _state.value = state
        if (state is ConnectionState.Disconnected) {
            _tv.value = null
        }
    }

    override fun onTvState(state: TvStateInfo) {
        _tv.value = state
    }

    override fun onCommandResult(status: CommandStatus) {
        _notice.value = status
    }

    fun clearNotice() {
        _notice.value = null
    }

    fun connect(host: String, port: Int) {
        controller.connect(host, port.toUShort())
    }

    fun disconnect() {
        controller.disconnect()
    }

    /** `sessionId = null` controls the TV's primary session. */
    fun media(sessionId: String?, action: MediaAction) {
        controller.sendMedia(sessionId, action)
    }

    fun setVolume(level: Int) {
        controller.sendVolume(VolumeAction.Set(level.coerceIn(0, 65535).toUShort()))
    }

    fun close() {
        connectivity.unregisterNetworkCallback(networkCallback)
        controller.disconnect()
        controller.close()
    }
}
