---
name: user-agent-check
description: Identify the browser, operating system, device or crawler behind a user agent, check whether an IP address really belongs to the crawler it claims to be, and write robots.txt rules that block categories of crawlers. Use when a task involves access logs, bots or robots.txt.
---

# User agent check

Use the free API at https://ua.tn3w.dev. It needs no key. With MCP, use the tools
`analyze_user_agent` and `generate_robots_txt` of https://ua.tn3w.dev/mcp instead.

Please send a `User-Agent` with a contact link of whoever runs you, such as
`my-app/1.0 (+https://example.com/contact)`, also when you read the web pages.

| Question | Request |
| --- | --- |
| What is this user agent? | `GET /api?ua={user agent}`, JSON |
| Is this crawler genuine? | `GET /api?ua={user agent}&ip={address}`, read `verified` |
| Rules that block crawlers | `GET /api/robots?tag=ai-crawler&tag=seo&path=/` |

Encode the user agent for the query.

## Reading the answer

- Anyone can send any user agent. Call a crawler genuine only if `verified` is true.
- `verified` false means the address does not belong to that crawler. If `verified` is missing, the
  crawler publishes no networks and cannot be checked.
- Fields without a value are left out.
- `signals` without `database` means the program is unknown and only looks like a bot.
- robots.txt is a request. Crawlers that ignore it must be blocked in the web server.

Categories: search-engine, ai-crawler, ai-fetcher, seo, monitoring, http-library, scanner, feed-reader,
social-preview, advertising, academic, archiver, browser-automation.

## Limits

1,000 requests in 10 seconds, then status 429 for 10 seconds. For whole log files work offline with
`pip install uaid`.

If requests fail, https://status.tn3w.dev/api/status says whether the service is down.

Full schema: https://ua.tn3w.dev/openapi.json
