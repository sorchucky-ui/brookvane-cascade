# Security policy

## Supported versions

| Version | Supported |
| --- | --- |
| 0.2.x | Yes |
| 0.1.x | No |

## Reporting a vulnerability

Please report suspected vulnerabilities privately through
[GitHub private vulnerability reporting](https://github.com/sorchucky-ui/brookvane-cascade/security/advisories/new).
Do not open a public issue for a vulnerability.

Include the affected version, operating system, steps to reproduce with synthetic input,
and the expected impact. Remove any confidential data before sending a report.
The maintainer will review the report and coordinate a fix and disclosure with the reporter.

## Scope

The tool processes local files and standard input offline. It does not send telemetry.
Release archives include SHA-256 checksums to detect accidental corruption or transfer errors.
Checksums alone do not authenticate the publisher.
