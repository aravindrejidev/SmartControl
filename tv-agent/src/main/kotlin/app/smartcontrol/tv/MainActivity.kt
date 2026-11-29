package app.smartcontrol.tv

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import kotlinx.coroutines.delay

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        ContextCompat.startForegroundService(this, Intent(this, AgentService::class.java))
        setContent { StatusScreen() }
    }
}

/** Step 2: shows what to type on the phone and whether a phone is connected. */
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

    MaterialTheme(colorScheme = darkColorScheme()) {
        Surface(modifier = Modifier.fillMaxSize()) {
            Column(
                modifier = Modifier.padding(64.dp),
                verticalArrangement = Arrangement.spacedBy(20.dp),
            ) {
                Text(
                    text = stringResource(R.string.app_name),
                    style = MaterialTheme.typography.displayMedium,
                )
                Text(
                    text = stringResource(R.string.pair_hint),
                    style = MaterialTheme.typography.titleLarge,
                )
                Text(
                    text = stringResource(R.string.label_ip, ip ?: stringResource(R.string.ip_unknown)),
                    style = MaterialTheme.typography.displaySmall,
                )
                ui.port?.let { port ->
                    Text(
                        text = stringResource(R.string.label_port, port),
                        style = MaterialTheme.typography.displaySmall,
                    )
                }

                val status = when {
                    ui.error != null -> stringResource(R.string.status_error, ui.error.orEmpty())
                    ui.controllerName != null ->
                        stringResource(R.string.status_connected, ui.controllerName.orEmpty())
                    ui.running -> stringResource(R.string.status_waiting)
                    else -> stringResource(R.string.status_starting)
                }
                Text(text = status, style = MaterialTheme.typography.headlineMedium)
            }
        }
    }
}
