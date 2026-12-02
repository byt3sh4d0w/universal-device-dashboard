# Remote device protocol — design only

Remote access is disabled and unimplemented. There is no listener, discovery service, pairing credential or remote command in the current application. This document is an extension contract, not evidence of remote support. Implementation starts only after the local MVP gates pass.

## Boundary and device identity

Keep the local collector independent of transports. A future authenticated agent feeds the same normalized snapshot model through a separate remote adapter. Extend `Device.connection` and status enums deliberately in a versioned contract; do not disguise a remote device as `local`/`online`. Use a random pairing identity with a public-key fingerprint, not a hostname or IP address as authentication.

## Pairing and transport

Pairing must require an explicit action on both endpoints, an expiring one-time challenge, and verification of the displayed fingerprint or short authentication code. Use a maintained TLS implementation with mutually authenticated identities after pairing. Never accept all certificates or use discovery advertisements as proof of identity. Store private keys in an OS credential store; no keys in frontend storage, logs, SQLite preferences or source code. Revocation must delete authorization and close active sessions.

Discovery is a separate user-enabled LAN feature. Advertise only minimal product/protocol metadata; do not broadcast process names or hardware inventory. Bind only the explicitly chosen interface. No public default binding or automatic firewall changes. Discovery is not needed for an explicit-address connection.

## Versioned messages

Initial handshake negotiates protocol version, device identity, capability IDs, measurement semantics and bounds. Reject unsupported versions and capabilities. Snapshot envelopes carry device ID, increasing sequence, source observation time, schema version and the normalized domains. The receiver also records monotonic local receipt time; remote wall clocks cannot establish freshness alone.

Initial design limits (not measured performance claims): one latest pending snapshot per connection, 1 MiB decoded message limit, five-second handshake deadline, heartbeat every ten seconds, stale after three missing heartbeats, and reconnect backoff of 1–30 seconds with jitter. Reject oversized payloads before allocation where the transport permits. Re-negotiate capabilities on reconnect and clear delta baselines after sequence reset or identity change.

## States and failure handling

Unpaired → pairing → connecting → online → stale/offline. Authentication failure requires user attention and must not fall back to plaintext. Reconnection reuses only a previously authorized identity. Unpairing blocks reconnection. Keep last readings visibly stale with their original observation/receipt time; never replace them with zero.

## Management

Remote metrics are read-only in the first remote increment. No generic shell or executable request. Any future process/service operation needs a distinct capability, local OS permission check, identity revalidation at the target, explicit confirmation, request expiry, replay protection and an outcome-only audit record. Pairing must not automatically grant management permissions.

## Required tests before a support claim

- Pairing success, wrong/expired challenge, fingerprint mismatch and revocation.
- Invalid certificate, unauthorized client, replayed operation and malformed/oversized message.
- Capability negotiation, unsupported schema, missing metrics and clock skew.
- Disconnect, timeouts, bounded buffering, restart/sequence reset and backoff cancellation.
- Real end-to-end metrics between two documented hosts with encrypted traffic and no automatic remote enablement.

Android/TV needs a separately authorized ADB or native agent adapter; ADB availability does not imply CPU/process visibility or secure remote pairing. Network/IoT devices need protocol-specific adapters and a threat review; no universal unrestricted probe is assumed.
