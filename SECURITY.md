# Security Policy

## Supported Versions

| Version | Supported |
| ------- | --------- |
| `0.1.x` | Yes       |

## Security Architecture

VeloDM is designed with local-first security in mind:
- **Token-Authenticated Local Bridge**: The browser extension communicates with VeloDM via a Native Messaging Host (`velodm-native-host`) or a localhost-only (`127.0.0.1`) HTTP bridge protected by a randomly generated `X-VeloDM-Token` header.
- **No Telemetry**: VeloDM does not collect analytics, crash telemetry, or user download histories. All task metadata is stored locally in SQLite under `%LOCALAPPDATA%\VeloDM\velodm.db`.
- **TLS via Rustls**: All HTTP/HTTPS connections use `reqwest` backed by `rustls-tls`.

## Reporting a Vulnerability

If you discover a security vulnerability in VeloDM (such as a bridge authentication bypass, command injection in sidecar invocation, or path traversal in filename sanitization), please **do not** open a public issue.

Instead, report it privately via **GitHub Security Advisories** ("Report a vulnerability" under the **Security** tab of this repository).

Please include:
- A clear description of the vulnerability and its potential impact.
- Steps to reproduce or a minimal proof-of-concept.
- The affected VeloDM version and operating system.

We aim to acknowledge reports within 72 hours and release a fix as quickly as possible.
