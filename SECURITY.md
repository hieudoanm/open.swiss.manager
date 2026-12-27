# Security policy

## Supported versions

The `master` branch and the rolling `latest` GitHub Release are supported. Security fixes are applied to the default branch first.

## Reporting a vulnerability

Do not disclose security vulnerabilities in public GitHub issues.

Please report privately through GitHub's private security advisory workflow for
this repository when available, or contact the maintainer through the channels
listed on <https://github.com/hieudoanm>.

Include reproduction steps, affected versions or commits, platform details, and
any relevant logs with secrets and personal data removed.

## Security posture

The project is designed around these constraints:

- local-first: no telemetry, analytics, accounts or unexpected network access;
- user files are only read or written at paths the user explicitly provides;
- dependencies are pinned and updated deliberately;
- no secrets, credentials or signing keys in the repository.

## Sensitive areas

Extra review is required for changes involving:

- file-system writes outside explicitly user-provided paths;
- shelling out to external commands or interpreting untrusted input;
- network requests and download verification;
- dependency updates;
- release signing and packaging.

## Personal data

Tournament databases contain player names and ratings. Example data must stay
fictional; never commit real tournament databases containing personal data
without consent.
