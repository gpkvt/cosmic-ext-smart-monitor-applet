# Agent instructions

These instructions apply throughout the COSMIC SmartEnergy Monitor repository. See [AI_USAGE.md](AI_USAGE.md) for the project's approach to AI-assisted development.

## Development principles

- Keep changes small, maintainable and idiomatic Rust. Prefer native Rust and libcosmic functionality over custom implementations.
- Fix root causes, minimize dependencies, remove unused code and avoid speculative features, unnecessary abstractions and compatibility layers.
- Inspect affected call sites and dependent functionality. Preserve unrelated behavior and existing user changes.
- For requested changes, outline the approach briefly and implement it immediately. Split larger tasks into manageable steps and continue until the agreed scope is complete.
- Ask before significant architectural, functional or destructive decisions. Refactor toward concrete objectives, not indefinitely.

## Measurements and performance

- Fetch and calculate measurements once per relevant update; reuse consistent cached snapshots across the panel, popup, notifications and exporters.
- Refresh data when its configured interval is reached and only when needed by visible UI, monitoring, notifications or enabled exporters. An explicit manual refresh bypasses normal interval gates.
- Keep network and disk operations off the UI thread. Avoid unnecessary polling, rendering, allocations, requests and writes.
- Preserve measurement accuracy. Distinguish measured, estimated, unavailable and stale values; never substitute zero for missing data.
- Prefer native device counters and historical measurements over estimates when available. Do not treat Hue or Netatmo readings as electricity measurements.
- Prometheus scrapes must use cached snapshots, not trigger device requests.

## COSMIC UI and localization

- Follow COSMIC design guidelines; prefer native widgets, spacing, typography, colors and theme handling.
- Keep panel and popup compact, responsive, accessible and visually consistent. Align related values and controls; hide irrelevant or unavailable information.
- Respect system locale, theme and scaling. Maintain complete English and German Fluent translations for user-facing text.
- Do not present mockups as implemented UI. Do not reintroduce removed features without explicit instructions.

## Configuration and security

- Preserve user settings and data. Versions before 0.9.99 are alpha and outside the compatibility scope.
- For future incompatible configuration changes, prefer one-time migration scripts to permanent compatibility code.
- Keep graphical and headless behavior consistent where applicable; headless installation remains optional.
- Never commit credentials, API keys, OAuth tokens, private keys or personal device data. Redact sensitive diagnostic output.
- Preserve secure defaults. Scope TLS exceptions to their intended integration and keep the unauthenticated Prometheus exporter local by default.

## Build and installation

- Application name: COSMIC SmartEnergy Monitor.
- Executable and Cargo package: `cosmic-smartenergy-monitor`.
- Application ID: `com.gpkvt.CosmicSmartEnergyMonitor`.
- Use `Cargo.toml` as the single source of truth for the version. Commit `Cargo.lock` and use locked dependency resolution.
- Always bump the application version for each completed change set before merging, following Semantic Versioning 2.0.0: PATCH for backward-compatible fixes and maintenance, MINOR for backward-compatible functionality, and MAJOR for incompatible changes to the supported public interface or configuration contract. Use the highest applicable increment for combined changes. Update both `Cargo.toml` and the application package entry in `Cargo.lock` in the same pull request; do not wait for a separate version-bump request. Do not publish a release or create a tag unless requested.
- Build with `cargo build --release --locked` or `make build`. Verify compilation locally when possible.
- Do not add automated tests or verification workflows unless explicitly requested. Run relevant existing checks when available.
- Keep install, uninstall and release procedures simple. Use `make install UPDATE=0` to install a local checkout without pulling; installation must not restart the entire COSMIC panel or dock.
- Do not install, restart services, publish releases or modify user configuration just to verify a code change.

## Repository workflow

- Push changes, create a focused pull request and merge it without waiting for CI, subject to repository permissions and required checks.
- Investigate and fix relevant build, workflow, security and repository errors encountered during the task.
- Keep end-user documentation concise and accurate. Maintain the offline MkDocs handbook in `docs/` and keep the README focused on installation and documentation entry points. Do not commit generated `site/` output or publish a documentation website. Remove obsolete files, assets, workflows, settings and documentation when removing functionality.
- Do not claim that changes were implemented, merged, compiled or verified unless they actually were.
- Report implemented changes, merged pull requests, limitations, unverified behavior and any required user actions. Disclose assumptions and material decisions not specified by the maintainer.
