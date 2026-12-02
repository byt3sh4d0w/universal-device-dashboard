# Packaging status

Tauri bundling is disabled while local runtime verification is incomplete. `npm run tauri -- build --debug --no-bundle` verifies a desktop executable without claiming an installer. Windows MSVC/WebView2 and Linux WebKitGTK prerequisites must be checked on their actual hosts. No installer, signing, auto-update or installation/uninstallation result is claimed. Original Kali/Debian packaging remains a future release target alongside Windows.
