package app.smartcontrol.tv

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import kotlinx.coroutines.delay

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        ContextCompat.startForegroundService(this, Intent(this, AgentService::class.java))
        setContent { StatusScreen() }
    }

    override fun onResume() {
        super.onResume()
        // The user may just have come back from the notification access settings.
        AgentStatus.update { it.copy(mediaAccess = hasNotificationAccess(this)) }
    }
}

/** Shows what to type on the phone, whether a phone is connected, and the media access state. */
@Composable
private fun StatusScreen() {
    val context = LocalContext.current
    val ui by AgentStatus.ui.collectAsState()
    val ip by produceState(initialValue = localIpv4(context)) {
        while (true) {
            delay(3_000)
            value = localIpv4(context)
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(Color(0xFF0B1220))
            .padding(64.dp),
        verticalArrangement = Arrangement.spacedBy(20.dp),
    ) {
        BasicText(
            text = stringResource(R.string.app_name),
            style = TextStyle(Color.White, 44.sp, FontWeight.Bold),
        )
        BasicText(
            text = stringResource(R.string.pair_hint),
            style = TextStyle(Color.White.copy(0.8f), 24.sp),
        )
        BasicText(
            text = stringResource(R.string.label_ip, ip ?: stringResource(R.string.ip_unknown)),
            style = TextStyle(Color.White, 36.sp, FontWeight.Medium),
        )
        ui.port?.let { port ->
            BasicText(
                text = stringResource(R.string.label_port, port),
                style = TextStyle(Color.White, 36.sp, FontWeight.Medium),
            )
        }

        val error = ui.error
        val controller = ui.controllerName
        val status = when {
            error != null -> stringResource(R.string.status_error, error)
            controller != null -> stringResource(R.string.status_connected, controller)
            ui.running -> stringResource(R.string.status_waiting)
            else -> stringResource(R.string.status_starting)
        }
        BasicText(
            text = status,
            style = TextStyle(Color(0xFF7BD88F), 30.sp, FontWeight.Medium),
        )

        if (ui.mediaAccess) {
            BasicText(
                text = stringResource(R.string.access_on),
                style = TextStyle(Color(0xFF7BD88F), 22.sp),
            )
        } else {
            BasicText(
                text = stringResource(R.string.access_off),
                style = TextStyle(Color(0xFFFFC857), 22.sp),
            )
            AccessSettingsButton(context)
        }
    }
}

@Composable
private fun AccessSettingsButton(context: Context) {
    val focusRequester = remember { FocusRequester() }
    var failed by remember { mutableStateOf(false) }
    var focused by remember { mutableStateOf(false) }

    // Put focus on the button so the remote's OK key works right away.
    LaunchedEffect(Unit) {
        runCatching { focusRequester.requestFocus() }
    }

    BasicText(
        text = stringResource(R.string.access_button),
        style = TextStyle(Color.White, 24.sp, FontWeight.Medium),
        modifier = Modifier
            .focusRequester(focusRequester)
            .onFocusChanged { focused = it.isFocused }
            .clip(RoundedCornerShape(16.dp))
            .background(if (focused) Color(0xFF3D8BFF) else Color(0xFF1F2A44))
            .clickable { failed = !openNotificationAccessSettings(context) }
            .padding(horizontal = 28.dp, vertical = 16.dp),
    )

    if (failed) {
        BasicText(
            text = stringResource(R.string.access_failed),
            style = TextStyle(Color.White.copy(0.8f), 20.sp),
        )
        val component = "${context.packageName}/${MediaListenerService::class.java.name}"
        BasicText(
            text = stringResource(R.string.access_adb, component),
            style = TextStyle(Color.White, 20.sp),
        )
    }
}

/** Opens the TV's notification access page. Returns false if this TV has no such page. */
private fun openNotificationAccessSettings(context: Context): Boolean = try {
    context.startActivity(
        Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    )
    true
} catch (e: Exception) {
    false
}
