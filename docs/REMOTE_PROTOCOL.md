# Remote device protocol

The desktop application starts without a remote listener. The [Android viewer](ANDROID_VIEWER.md) connects using an invitation code from the desktop Devices page. The standalone certificate-based agent remains available for the legacy pilot.

## Desktop pairing sessions

Starting sharing opens one listener on a selected private IPv4 address. The user chooses 30 minutes, one hour, two hours, or eight hours. A `UDD2-` invitation contains the address, big-endian port, 32-byte SHA-256 fingerprint of the PC certificate, and 16 random bytes, encoded as unpadded Base64URL. The PC can display the same data as a QR code. Enrollment consumes the invitation. An unused invitation expires after five minutes or when sharing ends, whichever comes first.

The phone verifies the exact certificate and its validity during TLS 1.3 before sending any credential. The application protocol accepts a one-byte operation. Enrollment (`1`) reads a 32-byte Android-generated random credential and the 16-byte invitation. A monitoring read (`2`) reads only the credential. A one-byte result indicates rejection (`0`) or acceptance (`1`). A successful monitoring read then sends the bounded telemetry frame. An already-enrolled credential can recover a lost enrollment acknowledgement. It cannot enroll another credential. TLS tickets and early data are disabled.

The PC stores the TLS identity and up to four SHA-256 viewer credential digests in Windows Credential Manager or Linux Secret Service. The phone can remember its credential and the pinned endpoint in Android Keystore-encrypted storage. A working trust store preserves authorization across desktop restarts. The PC owner must still start each sharing session. The PC closes the current socket when a viewer is revoked, and subsequent reads using that credential are rejected. Stop sharing closes the listener and ends monitoring. It preserves the trusted-phone list.

Each foreground refresh opens a new TLS connection. The PC advertises `_udd-viewer._tcp` over DNS-SD on the chosen interface while sharing. Its advertisement contains the private endpoint and an eight-byte prefix of the certificate fingerprint. Android uses this prefix to locate a saved PC after its address or port changes and verifies the complete fingerprint before transmitting credentials. Discovery also reports nearby PCs available for explicit pairing.

The current desktop frame adds optional `cpuPerCorePercent` (up to 256 logical CPUs), `networkReceiveBytesPerSecond`, `networkTransmitBytesPerSecond`, `batteryPercent`, and `gpuTemperatureCelsius`. Each has the same status/value structure as earlier metrics. Each network direction is available once all collected interfaces have a valid rate in that direction. GPU temperature uses the hottest normalized adapter reading where available. The legacy standalone agent still sends the original eight fields.

## Pairing audit

- The prior desktop protocol reused its invitation on every read. Version 2 consumes it after one enrollment and uses a separate monitoring credential. The PC compares invitation bytes and credential digests in constant time.
- Captured TLS records cannot be reused as application requests under a fresh TLS handshake. A copied invitation can still be used before its first redemption. A copied monitoring credential remains valid until revocation. Keep pairing codes and QR images private.
- Four rejected authentication attempts from one source address trigger a 30-second window in a bounded peer table. TLS exchanges have a five-second deadline. The listener handles one exchange at a time.
- The Android viewer accepts discovery only as an address hint. A device with an altered certificate cannot receive either credential. Read-only metrics exclude interface addresses, hardware identities, and process data.
- The text representation carries the same 128 random secret bits as the QR representation. The desktop generates the secret, the viewer sends it only after its pinned TLS handshake, and discovery publishes no secret or verifier. No short numeric or user-chosen code is accepted. This review covers the deployed high-entropy format. An offline-guessing guarantee for a future low-entropy format would require a separate protocol review.
- A successful revocation persists the removal before disconnecting the active socket. If persistence fails, revocation reports an error and the authorization remains active. A network peer's rejection quota is bounded by the 64-entry table. These are source-level observations. Wi-Fi reconnection, discovery and camera pairing still need a physical device test.

## Android pilot wire format

The PC listens on the explicitly selected private IPv4 address or loopback. It offers TLS 1.3 and requires a valid viewer certificate as well as an exact fingerprint match to the enrolled viewer leaf. The connection has a five-second total I/O deadline. The agent stops accepting connections after 15 minutes, and stopping the agent ends access. There are no transport commands, subscriptions, or inbound application payloads.

After authentication the agent sends a four-byte big-endian length followed by one UTF-8 JSON document, bounded to 16 KiB. There is no client request. The document contains `schemaVersion` (1), `sequence`, `sampledAtMs`, `cpuPercent`, `memory`, `storageUsedPercent`, `gpuPercent`, and `uptimeSeconds`. Metrics contain `status` and `value`, using explicit collector states and a null value for missing measurements. Memory reports `totalBytes` and `usedBytes`. Storage uses the first valid mount in lexicographical mount order, and GPU reports the highest supported adapter usage. The response excludes hardware identifiers, process rows, volume paths, and interface addresses. An unavailable or older-than-ten-second snapshot produces no frame.

## Additional remote architecture

Keep the local collector independent of transports. An authenticated agent can feed the same normalized snapshot model through a separate remote adapter. Extend `Device.connection` and status enums deliberately in a versioned contract. Authenticate via the pinned cryptographic identity.

### Pairing and transport

For future remote management, require a device-bound cryptographic identity and a distinct authorization scope. Keep private keys in an OS credential store and close active connections on revocation.

The opt-in listener advertises minimal discovery metadata on the selected interface. Explicit-address pairing works independently of discovery. The app makes no firewall or router changes.

### Versioned messages

Initial handshake negotiates protocol version, device identity, capability IDs, measurement semantics and bounds. Reject unsupported versions and capabilities. Snapshot envelopes carry device ID, increasing sequence, source observation time, schema version and the normalized domains. The receiver also records monotonic local receipt time; remote wall clocks cannot establish freshness alone.

Initial design limits (not measured performance claims): one latest pending snapshot per connection, 1 MiB decoded message limit, five-second handshake deadline, heartbeat every ten seconds, stale after three missing heartbeats, and reconnect backoff of 1–30 seconds with jitter. Reject oversized payloads before allocation where the transport permits. Re-negotiate capabilities on reconnect and clear delta baselines after sequence reset or identity change.

### States and failure handling

Unpaired → pairing → connecting → online → stale/offline. Authentication failure requires user attention and must not fall back to plaintext. Reconnection reuses only a previously authorized identity. Unpairing blocks reconnection. Keep last readings visibly stale with their original observation/receipt time; never replace them with zero.

### Management

Remote metrics are read-only in the first remote increment. No generic shell or executable request. Any future process/service operation needs a distinct capability, local OS permission check, identity revalidation at the target, explicit confirmation, request expiry, replay protection and an outcome-only audit record. Pairing must not automatically grant management permissions.

### Required tests for persistent pairing

- Pairing success, wrong/expired challenge, fingerprint mismatch and revocation.
- Invalid certificate, unauthorized client, replayed operation and malformed/oversized message.
- Capability negotiation, unsupported schema, missing metrics and clock skew.
- Disconnect, timeouts, bounded buffering, restart/sequence reset and backoff cancellation.
- Real end-to-end metrics between two documented hosts with encrypted traffic and no automatic remote enablement.

Android/TV needs a separately authorized ADB or native agent adapter; ADB availability does not imply CPU/process visibility or secure remote pairing. Network/IoT devices need protocol-specific adapters and a threat review; no universal unrestricted probe is assumed.
