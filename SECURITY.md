# Security Policy — SigmaOS-task-scheduler

## Reporting

Report suspected vulnerabilities privately to the repository maintainers via
GitHub Security Advisories on `AaryanSinghChauhan09/SigmaOS-task-scheduler`.
Do not open public issues for unpatched security bugs.

## Scope

This component executes scheduled jobs. Command injection via job specs,
privilege escalation through job environment, and insecure job-store
permissions are in scope.

## Practices

- No hardcoded secrets; credentials via env vars or the SigmaOS secret manager.
- Secure defaults: fail closed on invalid state, least-privilege job store (0600), atomic writes, no shell interpolation of job fields.
- `#![forbid(unsafe_code)]` enforced at crate root.
