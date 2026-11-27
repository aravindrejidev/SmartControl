# :mobile-app

Full controller app. Kotlin, Jetpack Compose, Liquid Glass UI.

Planned package layout `app.smartcontrol.mobile`:

```
MainActivity.kt
data/        EngineClient (wraps bindings), TvRepository, SavedTvStore
domain/      UI models, ControlContext, mappers from protocol types
discovery/   NsdDiscoveryProvider
ui/
  glass/     Liquid Glass components (from the supplied reference)
  theme/
  navigation/
  screens/   tvlist, pairing, nowplaying, remote, settings
```
