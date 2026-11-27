# :tv-agent

Lightweight Android TV companion. Minimal UI: setup / pairing screen (PIN, QR, IP, status).

Planned package layout `app.smartcontrol.tv`:

```
MainActivity.kt                  # setup screen
service/AgentService.kt          # foreground service owning the Rust Agent
media/MediaSessionTracker.kt     # MediaSessionManager + NotificationListenerService
media/MediaCommandExecutor.kt
volume/VolumeController.kt
activity/ActiveAppTracker.kt
input/KeyInjector.kt             # Step 6 (approach decided in spike)
input/TextInjector.kt
launch/AppLauncher.kt
discovery/NsdAdvertiser.kt
platform/AndroidPlatformHandler.kt   # implements Rust PlatformHandler
```
