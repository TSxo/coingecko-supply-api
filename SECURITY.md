# Security Policy

## Reporting a Vulnerability

Please report vulnerabilities privately, through GitHub's
[private vulnerability reporting](https://github.com/TSxo/coingecko-supply-api/security/advisories/new),
rather than in a public issue. Include what you found, how to reproduce it,
and its impact. You'll get a reply once the report has been looked into, with
either a fix or an explanation.

## Supported Versions

Only the latest release receives fixes.

## Scope

In scope: the service in `apps/` and `crates/`, the published container image,
and the Compose configuration.

The contracts in `contracts/` are test fixtures, deployed only on local Anvil
chains for exercising the service. They hold no value and are not intended for
production use.
