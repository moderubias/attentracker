## Attentracker 0.2.0 • public testing build

**Тестировщикам Windows 10/11** обычно нужен файл `Attentracker-windows-x86_64.zip` в разделе Assets. Распакуйте его и откройте `Attentracker.exe`. Для Ubuntu 24.04 на Intel или AMD выберите `Attentracker-linux-x86_64.deb`. На Android — `Attentracker-Android.apk`. Архивы Source code предназначены для разработчиков.

[Как пользоваться](https://github.com/moderubias/attentracker/blob/main/README.ru.md) · [Сообщить о результате](https://t.me/moderubias)

This is an early local-first activity tracker by the Kiyoro team. It records estimates in eight categories and never scores productivity. Start only with permission from those present.

- **Windows 10/11** · extract the matching ZIP and run Attentracker.exe. Requires WebView2.
- **Linux** · use the DEB on Ubuntu 24.04 or a compatible system, or the tarball with WebKitGTK 4.1 and the other runtime libraries installed.
- **macOS** · extract the Intel or Apple Silicon ZIP. The app uses an ad hoc signature and is not notarized. Windows binaries are not Authenticode-signed.
- **Android** · signed universal APK for Android 8+. Monitoring ends when the app leaves the foreground. Interaction time is app-local.
- **Developers** · the Rust SDK includes the standalone crate and API docs. The Apple SDK contains a static XCFramework, C header and Swift wrapper for iOS developers. No iPhone application is distributed.

### Before testing

Choose your signals explicitly. Speech can be background audio, and small phones can be missed. Work and conversation are hypotheses. No account is needed. See the [README](https://github.com/moderubias/attentracker#readme) for setup, limitations, attribution and testing contacts. Verify downloaded archives against SHA256SUMS.
