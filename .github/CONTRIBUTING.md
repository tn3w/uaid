# Contributing

Bug reports, new crawlers and code are welcome. Report bugs and ideas as
[issues](https://github.com/tn3w/uaid/issues/new) and security problems as [SECURITY.md](SECURITY.md)
says. For code, fork, branch off `main` and open a pull request with one topic.

## Who decides

[tn3w](https://github.com/tn3w) maintains uaid alone: reviews and merges changes, makes the releases
and answers security reports. Decisions are made in the open, in issues and pull requests, and anyone
can argue for a different one there. Everyone follows the [Code of Conduct](CODE_OF_CONDUCT.md).

New here? Add a missing crawler (one JSON entry, see below) or pick a
[good first issue](https://github.com/tn3w/uaid/labels/good%20first%20issue).

## Build and test

You need [uv](https://docs.astral.sh/uv/), and Rust for the website.

```sh
uv run ruff check && uv run ruff format --check && uv run pytest
uv build
```

```sh
cd site
gh release download robots -D data -p crawler-info.json -p 'robots-*.json'
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test --release
cargo run --release data    # http://127.0.0.1:8000
```

`tests/fuzz.py` sends random user agents and looks for crashes:

```sh
uv run --group fuzz --python 3.13 python tests/fuzz.py -max_total_time=60
```

## Layout

| path | holds |
| --- | --- |
| `data/` | crawlers, browsers and crawler networks, see [Data](../README.md#data) |
| `src/uaid/` | the package |
| `src/hatch_build.py` | turns `data/` into the indexed `rules.json` of the wheel |
| `tests/` | tests with real user agents and a labeled gold set |
| `site/` | [ua.tn3w.dev](https://ua.tn3w.dev), the same rules in Rust, with the API, the MCP server, `server.json` for the MCP registry and `postman.json` |
| `.github/*.py` | scripts of the daily `Robots` workflow |

## Add a crawler

Append an entry to `data/crawlers.json`:

```json
{
  "match": ["examplebot/"],
  "url": "https://example.com/bot",
  "instances": ["ExampleBot/1.0 (+https://example.com/bot)"],
  "description": "Example search engine crawler",
  "tags": ["search-engine"],
  "rdns": [".example.com"],
  "ranges": ["https://example.com/bot/ips.json"],
  "addition_date": "2026/12/26"
}
```

- `match` is lowercase and specific enough not to hit browsers. The longest rule wins.
- `instances` are user agents seen in the wild, without personal contact details.
- `rdns` and `ranges` need a page of the operator, or addresses that forward-confirm.
- Leave out `url`, `rdns` and `ranges` if there is none.

Refresh the networks with the reverse DNS file of iplore:

```sh
gh release download -R tn3w/iplore -p rdns-v4.rdns
uv run --only-group data python .github/crawler_ips.py rdns-v4.rdns
```

## Review

A change is merged when

- it covers one topic and is no larger than needed
- every bug fix and every major new feature comes with automated tests, which fail without the change
- the package keeps 100% test coverage and stays free of dependencies
- `src/uaid/` and `site/src/uaid.rs` still give the same answers
- it is safe: new dependencies, requests and workflow permissions need a reason
- it is in [CHANGELOG.md](CHANGELOG.md) if users notice it
- all checks on GitHub pass

## Style

Ruff and `cargo fmt` decide the format, Ruff and Clippy find mistakes, and any warning fails CI. Less
code beats more code. Self-documenting names, comments only for why, max 90 characters per line, early
returns, nesting below 4. Every source file starts with the copyright and license lines the others
have.

## Releases

Versions follow [Semantic Versioning](https://semver.org). Raise `version` in `pyproject.toml`, describe
the changes in [CHANGELOG.md](CHANGELOG.md) and publish a GitHub release with the tag `v<version>`. The
`Publish` workflow adds the newest networks, builds the package and uploads it to PyPI. No token is
stored: PyPI trusts the workflow itself.

## License

uaid is under the [Apache License 2.0](../LICENSE), and so is what you contribute.
