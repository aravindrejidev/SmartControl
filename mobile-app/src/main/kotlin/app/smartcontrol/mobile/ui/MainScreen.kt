package app.smartcontrol.mobile.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.smartcontrol.mobile.MainViewModel
import app.smartcontrol.mobile.R
import app.smartcontrol.mobile.ui.glass.GlassScaffold
import app.smartcontrol.mobile.ui.glass.LiquidBottomTab
import app.smartcontrol.mobile.ui.glass.LiquidBottomTabs

/** The whole app: a glass background, the current tab, and the glass tab bar. */
@Composable
fun MainScreen(viewModel: MainViewModel) {
    val contentColor = if (isSystemInDarkTheme()) Color.White else Color.Black
    var tab by rememberSaveable { mutableIntStateOf(0) }

    GlassScaffold { backdrop ->
        when (tab) {
            0 -> ConnectContent(viewModel, backdrop)
            else -> NowPlayingContent(viewModel, backdrop)
        }

        LiquidBottomTabs(
            selectedTabIndex = { tab },
            onTabSelected = { tab = it },
            backdrop = backdrop,
            tabsCount = 2,
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .navigationBarsPadding()
                .padding(horizontal = 36.dp, vertical = 16.dp),
        ) {
            LiquidBottomTab({ tab = 0 }) {
                TvIcon(contentColor)
                BasicText(stringResource(R.string.tab_tv), style = TextStyle(contentColor, 12.sp))
            }
            LiquidBottomTab({ tab = 1 }) {
                NowPlayingIcon(contentColor)
                BasicText(stringResource(R.string.tab_playing), style = TextStyle(contentColor, 12.sp))
            }
        }
    }
}
