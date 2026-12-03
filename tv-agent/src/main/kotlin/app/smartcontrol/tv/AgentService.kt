package app.smartcontrol.tv

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.provider.Settings
import java.util.UUID
import uniffi.sc_ffi.Agent
import uniffi.sc_ffi.AgentListener
import uniffi.sc_ffi.Peer

/** Keeps the Rust agent alive and listening while the TV app is installed and started. */
class AgentService : Service() {

    private var agent: Agent? = null
    private var tracker: MediaTracker? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        startAsForeground()
        startAgent()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int = START_STICKY

    override fun onDestroy() {
        tracker?.stop()
        tracker = null
        agent?.stop()
        agent?.close()
        agent = null
        AgentStatus.update { AgentUi() }
        super.onDestroy()
    }

    private fun startAgent() {
        if (agent != null) return
        val listener = object : AgentListener {
            override fun onControllerConnected(controller: Peer) {
                AgentStatus.update { it.copy(controllerName = controller.name) }
            }

            override fun onControllerDisconnected() {
                AgentStatus.update { it.copy(controllerName = null) }
            }
        }
        try {
            val mediaTracker = MediaTracker(this)
            val started = Agent(
                tvPeer(),
                DEFAULT_PORT.toUShort(),
                listener,
                AndroidPlatformHandler(mediaTracker),
            )
            agent = started
            tracker = mediaTracker
            mediaTracker.attach(started)
            mediaTracker.start()
            AgentStatus.update {
                it.copy(running = true, port = started.port().toInt(), error = null)
            }
        } catch (e: Exception) {
            AgentStatus.update { it.copy(running = false, error = e.message ?: "unknown error") }
        }
    }

    private fun startAsForeground() {
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(
                CHANNEL_ID,
                getString(R.string.notification_channel),
                NotificationManager.IMPORTANCE_LOW,
            )
        )
        val notification = Notification.Builder(this, CHANNEL_ID)
            .setContentTitle(getString(R.string.app_name))
            .setContentText(getString(R.string.notification_text))
            .setSmallIcon(android.R.drawable.ic_dialog_info)
            .setOngoing(true)
            .build()

        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(
                NOTIFICATION_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE,
            )
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }
    }

    private fun tvPeer(): Peer {
        val prefs = getSharedPreferences("smart_control_tv", Context.MODE_PRIVATE)
        val id = prefs.getString("device_id", null)
            ?: UUID.randomUUID().toString().also {
                prefs.edit().putString("device_id", it).apply()
            }
        val name = Settings.Global.getString(contentResolver, "device_name")
            ?.takeIf { it.isNotBlank() }
            ?: Build.MODEL
        return Peer(
            deviceId = id,
            name = name,
            model = Build.MODEL,
            osVersion = Build.VERSION.RELEASE,
            appVersion = APP_VERSION,
        )
    }

    companion object {
        const val DEFAULT_PORT = 48210
        const val APP_VERSION = "0.3.0"
        private const val CHANNEL_ID = "agent"
        private const val NOTIFICATION_ID = 1
    }
}
