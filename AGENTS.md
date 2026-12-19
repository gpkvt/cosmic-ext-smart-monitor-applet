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

## COSMIC UI/UX and localization

Consistency by implementation, not imitation: equivalent UI elements must share code, not merely appearance. Apply these requirements application-wide.

### Shared components and native design

- Use shared widgets for recurring layouts and interactions, with a single source of truth for spacing, padding, alignment, typography, icons and behavior. Pass content and actions to shared components instead of duplicating layouts or provider-specific styling.
- Prefer native libcosmic widgets, theme colors, spacing, typography and icons. Follow COSMIC design guidelines and established desktop interaction patterns; avoid unnecessary decorative backgrounds, borders and nested cards.
- Reuse section headers for room/group headers; share disclosure arrows, graph-add controls, device headers, bulb controls, table sorting, tooltips and graph rendering. Use native toggles for ordinary switches.
- Fix inconsistencies at their shared source. Inspect all consumers before changing a component, preserve unrelated behavior and preferences, and remove obsolete implementations. Keep abstractions simple and purposeful.

### Layout and information hierarchy

- Keep panel and popup compact, responsive, readable and visually consistent. Maximize usable width, avoid redundant margins and vertical spacing, and keep related measurements on one row where practical.
- Align comparable values using real columns, not inserted spaces. Reserve space for optional controls when needed for alignment; omit empty measurement columns when they serve no structural purpose.
- Avoid unnecessary popup resizing and mouse repositioning during navigation, including when the applet is in the bottom dock. Maintain smooth scrolling through graphs and heatmaps.
- Show useful summaries in collapsed sections and reveal details and graphs on expansion. Avoid redundant information and hide irrelevant or unsupported measurements. Use subtle separators and allow users to customize ordering and visibility without clutter.

### Tables, measurements and interaction

- Make data tables sortable using shared header controls and visible direction indicators. Sort underlying numeric values rather than formatted strings; keep missing values last in either direction. Table sorting must not alter graph chronology.
- Use consistent units, precision and locale-aware formatting; keep values and units together. Distinguish measured, estimated, cached, stale and unavailable values; never substitute zero for missing data.
- Make equivalent controls behave identically. Make the relevant header area clickable for disclosure, keep independent actions separate, and prevent accidental activation of adjacent controls.
- Use meaningful device-specific icons (bulbs for lights), recognizable interactive elements and helpful tooltips. Disable unavailable actions and preserve established interactions during refactoring.

### Graphs and visualization

- Use consistent, Grafana-inspired graphs within native COSMIC styling. Share rendering and management controls across measurement sources.
- Provide compact previews and larger interactive views, contextual hover values, meaningful legends, units and explanations, including for user-created graphs.
- Support appropriate visualization types and configurable ordering, sizing and graph settings without cluttering the main view.
- Graphs and tables must use the same underlying measurements and attribution rules.

### Loading and responsiveness

- Display configured sections immediately rather than waiting for network responses. Reuse available startup cache with clear cached/stale labeling; use compact loading indicators and avoid layout shifts when readings arrive.
- Keep network and disk operations off the UI thread, calculate measurements once and reuse them, and refresh/render only when necessary. Prioritize responsive interaction over unnecessary animations and continuous updates.

### Localization, accessibility and verification

- Maintain complete English and German Fluent translations; avoid hardcoded user-facing strings and accommodate varying translation lengths.
- Respect system locale, theme, scaling and accessibility settings. Maintain readable contrast and accessible interaction targets; do not rely solely on color for state. Give icon-only controls meaningful labels and tooltips.
- Verify compilation and actual visual behavior where possible. Do not present mockups or unverified implementations as verified UI. Do not reintroduce removed features without explicit instructions.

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
- Keep end-user documentation concise and accurate. Maintain the offline MkDocs handbook in `docs/` and keep the README focused on installation and documentation entry points. Publish the MkDocs handbook through GitHub Pages using GitHub Actions while preserving offline builds. Do not commit generated `site/` output. Remove obsolete files, assets, workflows, settings and documentation when removing functionality.
- Do not claim that changes were implemented, merged, compiled or verified unless they actually were.
- Report implemented changes, merged pull requests, limitations, unverified behavior and any required user actions. Disclose assumptions and material decisions not specified by the maintainer.
