# Master/slave architecture TODO

This file tracks the remaining work required for multiple COSMIC panel instances to behave as thin clients of one per-user monitoring worker. It records why each item matters and the implementation constraints so work can resume without rediscovering the architecture.

## Current architecture

- Applet instances elect one master with an advisory per-user `flock` in `src/master.rs`.
- The master owns polling, notifications and the optional Prometheus exporter.
- The master atomically publishes a private runtime JSON snapshot; local clients read it every 10 seconds through `src/remote.rs`.
- Local clients can forward FRITZ/Tasmota power and core Hue power/motion/group/scene commands through a mode-0600 Unix socket.
- The snapshot already contains the serialized `EnergyLedger`. That ledger includes battery simulation, daily energy, temperature history and device graph samples; `RemoteSnapshotLoaded` applies it to clients. **Energy/battery/graph state synchronization is implemented in the current code**, not an outstanding feature.
- The external HTTP headless client protocol remains intentionally read-only.

## Outstanding work

### 1. Forward all interactive device actions
**Why:** A secondary panel must not silently ignore controls or attempt provider requests with incomplete/local credentials. Every physical side effect must execute once, in the master.

**Implementation:**
- Extend `LocalCommand` with typed, validated variants for Hue light power, motion enablement, group power and scene cycling, and any other device action exposed by the UI.
- Serialize stable IDs and primitive values only; do not serialize UI `Message` values containing `&'static str`, transient UI state or provider response objects.
- [x] Route FRITZ/Tasmota power, Hue light power, Hue motion enablement, group power and room-scene cycling in `handle_message_inner` before the generic remote-client action guard.
- [x] Forward Hue brightness and color changes with resolved reachable light IDs and validated brightness/xy values; the master revalidates capabilities and refreshes authoritative Hue state.
- Validate target existence/reachability and pending-operation state again in the master handler. The client-side check is only for immediate feedback and is not a security boundary.
- [x] Add an explicit protocol version envelope and reject unsupported versions; bound each socket read so an abandoned local connection cannot stall the master command listener. Keep transport acceptance distinct from provider completion; the authoritative snapshot must reflect the result and failures must be surfaced to the originating client.
- Keep external HTTP clients read-only.

### 2. Make settings changes authoritative on the master
**Why:** Multiple applet processes currently load and can persist their own settings. Client-side writes can race with the master, while monitoring configuration and polling cadence must have one source of truth.

**Implementation:**
- Send a versioned settings-update command from local clients to the master, using the existing `FritzSettings` serialization contract rather than attempting to serialize UI messages.
- The master validates the received settings, applies them to its `AppModel`, persists them using the existing settings writer, and initiates only the source refresh/reconfiguration required by changed fields.
- Include the authoritative settings (or a deliberately scoped public settings snapshot) in the local snapshot so all clients converge after acceptance.
- Ensure clients never persist shared settings locally while connected to `local://master`; report rejected writes instead of displaying false success.
- Preserve secrets only in the same-user private local IPC/snapshot files (0600); never expose them through the unauthenticated HTTP snapshot endpoint or diagnostics.
- Define conflict behavior: master serializes updates and applies last accepted update; clients refresh after each acknowledged update.

### 3. Add automatic master failover
**Why:** Today a client stays a client forever if the elected master exits. Monitoring, notifications and exports then stop until the panel restarts.

**Implementation:**
- Replace the one-shot election flag with a guard that can attempt nonblocking lock acquisition after startup and retain the acquired file descriptor for the full master lifetime.
- Clients retry only after a failed/stale local snapshot or a bounded health-check interval; do not spin or poll the lock every UI tick.
- On successful promotion, transition that process into the full master lifecycle: load authoritative settings and energy ledger, start all configured providers, publish the first snapshot, and acquire/start the exporter and command listener.
- Ensure only the lock owner may publish snapshots, execute commands, send notifications or export metrics.
- Clean up the Unix socket only when owned by the current master; never unlink another live master's socket.
- Test simultaneous promotion attempts and master termination to prove the advisory lock yields exactly one successor.

### 4. Close remaining lifecycle and consistency gaps
**Why:** A snapshot-only client can still display stale state after a command or during master restart. The transport must not claim that a device operation succeeded merely because a message entered an event queue.

**Implementation:**
- Give local commands request IDs and explicit accepted/rejected responses; correlate completion with the originating client where practical.
- Publish immediately after state-changing operations and expose freshness/worker status in snapshots.
- Keep the 10-second periodic refresh as a fallback, not the primary command feedback path.
- [x] Bound command frame size and the overall frame deadline; reject malformed frames and unknown protocol versions. The listener processes one accepted connection at a time (concurrency is therefore capped at one). Remaining: return correlated provider-completion results.
- [x] Refuse to replace unexpected or live local command socket paths; remove only stale same-UID sockets. Remove the socket on shutdown only when its device/inode still matches the socket created by this master.
- [x] Local snapshot readers reject symlinks, non-regular files, files owned by another UID, and files accessible by group/other; enforce the 4 MiB read limit after opening with `O_NOFOLLOW`.
- [x] FRITZ and Hue light/group power controls on local clients remain pending until a master snapshot confirms the requested state; an 8-second confirmation deadline reports an unconfirmed operation instead of treating socket queue acceptance as success. Already-satisfied Hue targets are excluded so an old snapshot cannot falsely confirm a new transition.
- [x] Hue motion-enable controls on local clients remain pending until the master snapshot reports the requested `motion_enabled` state for the matching motion service ID; an 8-second deadline reports unconfirmed state. Brightness and color controls wait for matching master snapshot values (brightness tolerance 0.5%, color xy tolerance 0.002) with an eight-second timeout.
- [x] Hue scene cycling waits for a per-room revision published by the master only after a successful Bridge recall. The revision is timestamp-backed across master restarts and confirms rooms with one scene or cycles that return to the same scene ID; an eight-second timeout reports an unconfirmed operation.
- [x] When local FRITZ/Tasmota power, Hue power or Hue motion confirmation times out, restore the normal ten-second snapshot cadence (or retain one-second polling while another command is pending) instead of leaving the panel in pending-command polling mode.
- Keep runtime snapshot publication paths owned by the current UID and mode 0600.
- [x] Local panel clients distinguish monitoring-master connection and integration errors from external headless-client errors; report snapshots as stale once the publisher has missed its own scheduled refresh by 60 seconds, or when they are more than 60 seconds in the future.

### 5. Runtime verification on multi-monitor COSMIC
**Why:** Compilation alone cannot prove that multiple applet instances elect one worker or that controls and notifications are not duplicated.

**Implementation / acceptance:**
- Start applets on three monitors; verify exactly one master log entry and only one provider polling stream.
- Trigger FRITZ/Tasmota and Hue controls from a secondary monitor; verify the master executes once and every panel converges to the same state.
- Change a setting on a secondary monitor; restart a panel and then the master; verify the setting remains authoritative.
- Verify battery level, daily energy, graph samples and alert state remain consistent across clients and master restart.
- Terminate the master; verify one client promotes, starts monitoring and becomes the sole notification/exporter owner.
- Confirm that stopping all applets removes the command socket and does not leave a stale worker.

## Completed foundations

- [x] Single-master election using per-user advisory lock.
- [x] Local atomic snapshot transport and secondary-client display.
- [x] Master-only notifications and Prometheus listener.
- [x] Local FRITZ/Tasmota power on/off command forwarding.
- [x] Local Hue light power, motion enablement, group power, room-scene, brightness and color command forwarding.
- [x] Energy ledger, battery simulation and graph history included in snapshots and applied by clients.

## Not in scope

- The separate `--headless` implementation is still its own monitoring lifecycle. Unifying it with the applet worker requires extracting a shared monitoring service and should be handled separately from making panel instances share one master.
- Remote HTTP clients remain read-only by design; do not expose the local command socket functionality over the unauthenticated HTTP exporter.
