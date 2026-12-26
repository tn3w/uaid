# Security policy

## Reporting

Report vulnerabilities privately through
[GitHub security advisories](https://github.com/tn3w/uaid/security/advisories/new). Do not open
public issues for them. Include the version, steps to reproduce and the impact. Expect a first reply
within a week, and a fix or a plan before anything is published. Reporters are named in the advisory
unless they prefer not to be.

## Supported versions

Only the latest release and the current `main` receive fixes.

## Scope

In scope: the Python package, [ua.tn3w.dev](https://ua.tn3w.dev) with its API and MCP server, the
published data files and the release workflows. This includes crashes and hangs on crafted user
agents, and addresses that `verify` wrongly confirms.

A crawler that is missing or named wrongly is a bug, not a vulnerability: please open an
[issue](https://github.com/tn3w/uaid/issues/new).

## What you can expect

- The package sends nothing. Only `verify(..., lookup=True)` asks DNS.
- Any text is accepted as a user agent. It cannot run code, and only its first 4096 characters are
  read.
- `verify` confirms a crawler only from networks its operator publishes or that reverse and forward
  DNS confirm.

A user agent is only a claim, and anyone can send any. `is_bot` and `identify` find programs that say
who they are, not those that imitate a browser. Use `verify` before you trust a crawler.

## How uaid is protected

Everything that comes from outside is untrusted:

| From outside | What could go wrong | Protection |
| --- | --- | --- |
| User agents | Crafted text crashes or slows down your program | Plain substring search without regular expressions, limited length, fuzzed on every change |
| Reverse DNS names | A server calls itself Googlebot | The name must lead back to the same address |
| Published IP lists | Broken or private ranges | Only public networks are taken, and every release contains a fixed copy |
| Requests to the website | Endless input, foreign markup | User agents are cut at 4096 characters, templates escape text, Rust without `unsafe` |
| Packages and actions | Stolen tokens, changed dependencies | No stored publishing token, lock files, actions pinned to a commit |

The package has no dependencies. CodeQL, Semgrep and OpenSSF Scorecard check every change to `main`
and run every week. Dependabot reports dependencies with known vulnerabilities.

## Verify a release

The files on PyPI and the data files of the
[`robots` release](https://github.com/tn3w/uaid/releases/tag/robots) have signed build provenance. This
checks that GitHub built them from this repository:

```sh
pip download --no-deps uaid
gh attestation verify uaid-*.whl -R tn3w/uaid
```

Files published before version 2.3.0 lack it here, but PyPI shows its own attestations for them.

## Known limits

- Networks are as old as the release. New addresses of a crawler are only confirmed after an update or
  with `lookup=True`.
- `lookup=True` trusts the DNS resolver of your system.
- Behind a proxy, `verify` is only as good as the client address your proxy reports.
