# Contributing

Contributions to COSMIC SmartEnergy Monitor are welcome. Follow the [code of conduct](CODE_OF_CONDUCT.md), [accessibility guide](ACCESSIBILITY.md) and [support guidance](SUPPORT.md).

Read [README.md](README.md) and [AGENTS.md](AGENTS.md) for development requirements. Keep changes focused, prefer native COSMIC widgets, preserve user settings and data, and protect device credentials, OAuth tokens, device switching and exporter exposure. Use fixtures rather than real devices or accounts in automated checks.

## Pull requests

1. Search existing issues and pull requests; create a dedicated branch.
2. Explain the problem and change, and update relevant documentation.
3. Run the existing repository checks and `cargo build --release --locked`; report checks run and limitations.
4. Review the diff for secrets, unrelated edits and security implications.

Respect the existing [license](LICENSE). Report vulnerabilities privately using [SECURITY.md](SECURITY.md).
