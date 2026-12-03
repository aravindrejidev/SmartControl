package app.smartcontrol.tv

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** What the TV screen shows. */
data class AgentUi(
    val running: Boolean = false,
    val port: Int? = null,
    val controllerName: String? = null,
    val error: String? = null,
    /** Notification access granted: the phone can see what is playing. */
    val mediaAccess: Boolean = false,
)

/** Shared between [AgentService] (writes) and the activity (reads). */
object AgentStatus {
    private val _ui = MutableStateFlow(AgentUi())
    val ui: StateFlow<AgentUi> = _ui.asStateFlow()

    @Synchronized
    fun update(transform: (AgentUi) -> AgentUi) {
        _ui.value = transform(_ui.value)
    }
}
