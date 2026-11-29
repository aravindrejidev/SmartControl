package app.smartcontrol.mobile.data

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import uniffi.sc_ffi.ConnectionState
import uniffi.sc_ffi.Controller
import uniffi.sc_ffi.ControllerListener
import uniffi.sc_ffi.DisconnectReason
import uniffi.sc_ffi.Peer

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

    private val _tv = MutableStateFlow<Peer?>(null)
    val tv: StateFlow<Peer?> = _tv.asStateFlow()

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

    override fun onTvInfo(tv: Peer) {
        _tv.value = tv
    }

    fun connect(host: String, port: Int) {
        controller.connect(host, port.toUShort())
    }

    fun disconnect() {
        controller.disconnect()
    }

    fun close() {
        connectivity.unregisterNetworkCallback(networkCallback)
        controller.disconnect()
        controller.close()
    }
}
