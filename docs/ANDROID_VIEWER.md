# UDD Mobile

The Android viewer graphs CPU, memory, storage and GPU readings from a PC, with uptime and the last sample time. Pair from the desktop app using a session code. The phone and PC must be on the same private network, with a route between them.

Overview shows full-width CPU, memory, GPU, storage, network, battery and GPU temperature cards in one scrolling column. Performance contains selectable logical CPU cores. An unavailable reading leaves a gap. Inline charts show up to one minute of live readings.

Tap **Fullscreen chart** to freeze the current in-memory samples for one metric. Drag across the graph to inspect a value and timestamp. The time-range menu offers 30 seconds, 1 minute, 5 minutes and 15 minutes as enough history accumulates. **Earlier** and **Later** move by half a window. Closing the fullscreen view returns to the live chart. History is held in memory for the current PC session.

## Connect over Wi-Fi

1. In the desktop dashboard, open **Devices → Remote devices**. Confirm the PC IPv4 address, choose a sharing duration, and select **Start sharing**.
2. Copy the code or select **Show QR code**. On the phone, use **Scan QR**, **Open QR image**, or paste the code. Tap **Connect**. The invitation is single-use and expires after five minutes.
3. Leave the viewer in the foreground for live readings. If you chose **Remember this PC**, the phone reconnects while the PC allows sharing. The desktop list of trusted phones can revoke individual access. **Stop sharing** turns the listener off.

The viewer reports nearby UDD PCs through Android network service discovery. Use a QR code or invitation for first-time enrollment. Keep pairing codes and QR images private. [Android Network Service Discovery](https://developer.android.com/reference/android/net/nsd/NsdManager)

If the suggested address belongs to another adapter, enter the PC’s Wi-Fi IPv4 address before starting. Windows Firewall and Wi-Fi client isolation can affect reachability.

## Build the Android app

From `android-viewer/`, build with Android SDK platform 34 and a Java 17 toolchain for Gradle. The viewer requires Android 10 or later. It uses ZXing Core for local decoding of QR images. [ZXing Core](https://central.sonatype.com/artifact/com.google.zxing/core/3.5.4)

```powershell
gradle assembleDebug
```

The Windows SDK-only build can also produce and verify a signed debug APK. Run from the repository root with your SDK and JDK paths:

```powershell
.\android-viewer\build-sdk.ps1 -Sdk 'C:\path\to\Android\Sdk' -Jdk 'C:\path\to\jdk'
```

The SDK-only script uses JDK 24 or newer to prepare class metadata for the SDK 34 dexer. It verifies the pinned ZXing checksum, then signs and verifies the replacement using the existing debug key. Install `android-viewer/build/sdk/udd-viewer-debug.apk` on your Android device.

## Legacy certificate pilot

This section documents the earlier certificate-enrollment APK and the separate standalone agent. Use the pairing-code or QR workflow above for the current viewer.

The standalone PC agent remains available for the original certificate-based test and requires a compatible legacy viewer. Build from the repository root:

```powershell
cargo build --manifest-path src-tauri/Cargo.toml --locked --release --features remote-agent --bin udd-remote-agent
```

### Enroll one Android phone on Windows

1. On the PC, identify its private IPv4 address. Use your actual address in place of `192.168.1.25` below. The server certificate will contain that exact address.
2. Run the helper in PowerShell. It creates certificates valid for one day in a new per-user directory and asks you to choose a password for the phone’s `.p12` identity package. Use the OpenSSL path for your machine.

   ```powershell
   .\scripts\prepare-android-viewer.ps1 -PcAddress 192.168.1.25 -OpenSsl 'C:\Program Files\Git\usr\bin\openssl.exe'
   ```

3. Transfer only `pc-ca.pem` and `viewer.p12` to the phone over a channel you control. Import `viewer.p12` as a user certificate through Android Settings using the package password. Select `pc-ca.pem` in the UDD viewer and compare its SHA-256 fingerprint with the one printed on the PC. Keep `pc-key.pem` on the PC and keep the pairing directory private. The PC agent in this pilot reads an operator-managed PEM key.
4. Start the agent with the four certificate files in the directory printed by the script. For example, after changing to that directory, using absolute path to the built binary:

   ```powershell
   & 'C:\path\to\udd-remote-agent.exe' 192.168.1.25:7443 pc-cert.pem pc-key.pem pc-ca.pem viewer-cert.pem
   ```

5. In the Android viewer, enter the same address and port and select the installed client identity. Refresh to read a new sample. Stop the PC agent with **Ctrl+C** when finished. The agent also stops after 15 minutes. If TCP access is blocked, the host firewall or Wi‑Fi isolation can prevent a connection. The agent makes no firewall or router changes.

The **Verify PC certificate** dialog accepts one DER or PEM CA file. If Android cannot open the file, select **Paste certificate text** and paste the complete public `pc-ca.pem` contents or the Base64 encoding of `pc-ca.cer`. Compare the displayed SHA-256 fingerprint with the PC before accepting it. The `viewer.p12` package is used by Android Settings for the phone’s identity.

To revoke the phone immediately, stop the agent. To enroll a different phone in the legacy pilot, generate a fresh set of certificates and restart with that viewer’s certificate. Confirm the new fingerprint before connecting.
