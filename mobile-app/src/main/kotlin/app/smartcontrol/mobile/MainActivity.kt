package app.smartcontrol.mobile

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
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import uniffi.sc_ffi.engineVersion
import uniffi.sc_ffi.samplePingJson

/** Step 1 smoke test: proves the Rust engine is packaged and callable from Kotlin. */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { SmokeScreen() }
    }
}

@Composable
private fun SmokeScreen() {
    val version = remember {
        runCatching { engineVersion() }.getOrElse { "Rust load failed: ${it.message}" }
    }
    val ping = remember {
        runCatching { samplePingJson() }.getOrElse { "n/a" }
    }

    MaterialTheme {
        Surface(modifier = Modifier.fillMaxSize()) {
            Column(
                modifier = Modifier.padding(24.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(
                    text = stringResource(R.string.app_name),
                    style = MaterialTheme.typography.headlineMedium,
                )
                Text(text = version)
                Text(text = ping)
            }
        }
    }
}
