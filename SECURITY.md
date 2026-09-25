# Security Policy

## Supported versions

durable-ice is pre-1.0. Security fixes go into the latest release only.

## Reporting a vulnerability

Email **info@durableprogramming.com** with "durable-ice security" in the
subject. Please do not open a public issue for a vulnerability.

Include what you can of:

- the affected crate and version (or commit),
- what an attacker can do, and under what conditions,
- a minimal reproduction: a stylesheet, a sequence of intents, or a
  test case.

You will get a reply within 48 hours. We will agree a disclosure date
with you, credit you in the release notes unless you would rather we
didn't, and ship the fix before publishing details.

## Scope

The parts of durable-ice most worth attacking are the ones that read
untrusted input:

- **Stylesheet loading** (`durable-ice-style`): `.trongo` files are
  evaluated by Trongoscript. An app that loads stylesheets from users
  should treat a crash, hang, or unbounded allocation during loading as
  a vulnerability.
- **Text input** (`durable-ice-component-text-input`): length limits
  and character filters are enforced on edits. A way to get past either
  is in scope.

Bugs in the apps built on durable-ice belong with those apps.
