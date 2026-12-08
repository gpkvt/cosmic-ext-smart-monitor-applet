# AI usage

COSMIC SmartEnergy Monitor is developed with AI assistance, including OpenAI's ChatGPT. AI tools may contribute substantially to code, documentation and repository maintenance under the direction of the project maintainer.

## How AI is used

AI assistance may be used for implementation and refactoring, bug investigation, code review, translations, documentation, build and release troubleshooting, and preparing or merging pull requests. The degree of assistance varies by change; no reliable percentage of AI-generated code is claimed.

The maintainer sets project goals, requirements and priorities. Automated agents may carry out routine development and repository tasks within those instructions. This does not imply that every line has received individual human review or that every change has been tested on physical devices.

## Quality and accountability

AI-generated suggestions can be incorrect, incomplete or insecure. Contributions are subject to the same project requirements regardless of how they were produced. Relevant changes should be inspected and built where practical, and limitations or unverified behavior should be disclosed. See [AGENTS.md](AGENTS.md) for the development and verification rules.

The project maintainer remains responsible for project decisions and accepts bug reports and corrections through the normal repository channels. Users should not treat energy estimates as certified billing measurements or assume that monitoring and notifications are infallible.

## Privacy and security

Do not provide AI tools with credentials, access tokens, private keys, personal configuration files or identifiable household/device data. Use redacted logs and minimal reproductions when investigating issues.

AI-assisted development is distinct from the application's runtime behavior. The application does not require an AI service to monitor devices or calculate readings. Optional external integrations and their data access are described in [README.md](README.md).

## Licensing and contributions

AI-assisted contributions are subject to the repository's existing license and contribution requirements. Contributors should respect third-party licenses and attribution obligations, avoid incorporating material they do not have permission to use, and disclose material AI assistance and known limitations in pull requests when relevant.
