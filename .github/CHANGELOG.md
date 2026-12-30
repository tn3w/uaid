# Changes

Versions of the Python package. The website and the data files of the
[`robots` release](https://github.com/tn3w/uaid/releases/tag/robots) are updated in between.

## 2.4.0 (2026-12-30)

- 46 new crawlers, including GeneralRetrievalBot, AgentNativeBot, PromoPilotBot and agentcensus, and
  79 new user agents
- `verify` confirms these four
- AgentNativeBot is no longer taken for VeBot, nor the crawler of wellknown.network for WellKnownBot
- Crawlers known by a contact address get their name and version, such as Glama
- `verify` and `networks` no longer take an IPv6 address like `::66.249.66.1` for the IPv4 address in it
- `lookup=True` asks again after a DNS error instead of remembering it, and survives malformed names
- Names, versions and models are right after a character that grows in lowercase, and in a user agent
  that was cut off
- The command line reads lines that are not valid UTF-8
- Crawler networks from 2026-12-30, without addresses misread from style sheets

## 2.3.0 (2026-12-26)

- 54 new crawlers, including AIWebIndex, SofyaBot, Glama and CartographerBot, and 89 new user agents
- `verify` confirms AIWebIndex, SofyaBot, AgentTrustBot and Glama
- RankSharkBot is no longer taken for HarkBot, nor AIWebIndex for WebIndex
- Crawler networks from 2026-12-26, now also those of WebPageTest and Internet Measurement
- The package and the data files have signed build provenance

## 2.2.0 (2026-12-20)

- 16 new crawlers, including KakaoBot, MirendilBot and pircrawl, and 56 new user agents
- The OpenCode CLI is no longer identified as GitHub Copilot
- `verify` confirms MirendilBot through its published IP list

## 2.1.0 (2026-12-11)

- 118 new crawlers and 301 new user agents
- `verify` confirms Infrawatch and Genome
- Every release bundles the newest crawler networks

## 2.0.0 (2026-11-21)

- **Breaking:** `identify` describes every user agent and returns a dict for browsers too. `bot` tells
  the two apart, and keys without a value are left out
- Browser, engine, system, device, brand, model and processor
- `verify` and `networks` check crawler addresses offline, with `lookup=True` also by DNS
- Unknown bots get a name, version, contacts and the signals that gave them away
- `agents` and `robots_txt` write robots.txt rules
- Command line: `python -m uaid`

## 1.3.0 (2026-11-20)

- `identify` returns the name of the crawler
- Security: Google crawlers are no longer confirmed by `.googleusercontent.com`, nor others by
  `.amazonaws.com`, names that any customer of these clouds can have
- DNS suffixes of Dataprovider, Barkrowler, Recorded Future and RiverBot
- New crawlers, including Codex, DoubaoBot and Crawlspace

## 1.1.2 (2026-11-15)

- The actual bot wins over the library or engine it runs on, such as ShapBot over Lightpanda
- Ordinary browsers with the token MDDS are no longer bots

## 1.1.1 (2026-11-15)

- 6 new crawlers, two of which were not detected as bots before

## 1.1.0 (2026-11-14)

- 1570 new crawlers from public lists

## 1.0.0 (2026-11-14)

- Lookups are 14 times faster
- `None` is accepted as a user agent

## 0.1.0 (2026-11-14)

- First release
