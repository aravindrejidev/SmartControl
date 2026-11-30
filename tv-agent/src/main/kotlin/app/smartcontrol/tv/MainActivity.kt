package app.smartcontrol.tv

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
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
}

/** Shows what to type on the phone and whether a phone is connected. */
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
    }
}
