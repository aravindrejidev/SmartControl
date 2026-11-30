# Third-party code

## AndroidLiquidGlass / Backdrop (Kyant0), Apache License 2.0

- Library: `io.github.kyant0:backdrop` 2.0.1 and `io.github.kyant0:shapes` 1.2.1, used as Maven dependencies.
- Source: https://github.com/Kyant0/AndroidLiquidGlass
- Copied into `mobile-app/src/main/kotlin/app/smartcontrol/mobile/ui/glass/`: `LiquidButton`, `LiquidSlider`,
  `LiquidToggle`, `LiquidBottomTab`, `LiquidBottomTabs`, and in `glass/utils/`: `DampedDragAnimation`,
  `DragGestureInspector`, `InteractiveHighlight`. Only package names (and one `awaitFrame` import) were changed;
  each file keeps a header saying so.
- Original license text: `third_party/AndroidLiquidGlass-LICENSE`.

`GlassScaffold`, `GlassCard` and `GlassTextField` are this project's own code; `GlassCard` follows the dialog
recipe from the catalog.

## Device support of the glass effects

Blur needs Android 12 (API 31), the lens refraction shader needs Android 13 (API 33). On older phones the library
skips those effects and the components still work as flat translucent surfaces. `minSdk` stays 26.
