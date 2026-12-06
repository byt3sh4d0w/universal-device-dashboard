# Windows executable and installer

Use the [Windows setup](../README.md#windows-with-msys2-ucrt64) to configure Rust, Node.js, and the MSYS2 UCRT64 tools. From the project root, build the x64 app, then compile the Inno Setup script.

```powershell
npm.cmd run tauri -- build --no-bundle
$version = (Get-Content package.json -Raw | ConvertFrom-Json).version
& 'C:\Inno Setup 7\ISCC.exe' "/DDashboardVersion=$version" '.\packaging\windows.iss'
```

- App executable: `src-tauri/target/release/universal-device-dashboard.exe`. Keep the adjacent `WebView2Loader.dll` with the GNU build if you move it.
- Installer: `build/windows/universal-device-dashboard-<version>-x64-setup.exe`.

After verifying a replacement Windows executable, installer, or [Android APK](../docs/ANDROID_VIEWER.md), remove superseded generated copies from the project. Keep the current builds, their runtime dependencies, and signing files.

Change the `ISCC.exe` path if Inno Setup is installed elsewhere. You can also open [windows.iss](windows.iss) in the Inno Setup IDE and compile it. The script installs into the current user's local Programs folder and adds a Start menu shortcut.

The installer includes the WebView2 loader. The target PC needs the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) to display the dashboard. These builds are unsigned. Test installation, launch, and uninstallation on a clean target PC before distributing it, and complete the [release checklist](../docs/RELEASE_CHECKLIST.md).
