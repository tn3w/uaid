use crate::{
    catalog::{
        CATALOG, Entry, Field, Restrictions, Robots, TAGS, Tag, hostname, slugify,
    },
    charts::{Bars, Lines, Split, number, percent},
    uaid::{self, BROWSERS, CRAWLER_IPS},
};
use askama::Template;
use indexmap::{IndexMap, IndexSet};
use serde_json::json;
use std::{cmp::Reverse, collections::BTreeMap};

const SITE: &str = "https://uaid.tn3w.dev";
const SHOWN_NETWORKS: usize = 400;
const SHOWN_TOKENS: usize = 40;

pub const ROBOTS_TXT: &str = "User-agent: *\nDisallow: /api\nDisallow: /?\n\
    Sitemap: https://uaid.tn3w.dev/sitemap.xml\n";

mod filters {
    #[askama::filter_fn]
    pub fn number(
        value: impl std::borrow::Borrow<usize>,
        _: &dyn askama::Values,
    ) -> askama::Result<String> {
        Ok(crate::charts::number(*value.borrow()))
    }

    #[askama::filter_fn]
    pub fn literal(
        value: impl std::fmt::Display,
        _: &dyn askama::Values,
    ) -> askama::Result<String> {
        Ok(serde_json::Value::String(value.to_string()).to_string())
    }

    #[askama::filter_fn]
    pub fn quote(
        value: impl std::fmt::Display,
        _: &dyn askama::Values,
    ) -> askama::Result<String> {
        let mut quoted = String::new();
        for byte in value.to_string().bytes() {
            if byte.is_ascii_alphanumeric() || b"_.-~/".contains(&byte) {
                quoted.push(byte.into());
            } else {
                quoted.push_str(&format!("%{byte:02X}"));
            }
        }
        Ok(quoted)
    }
}

struct Page {
    path: String,
    title: String,
    description: String,
    crumbs: Vec<(String, String)>,
}

impl Page {
    fn schema(&self) -> String {
        let home = ("Home".to_string(), "/".to_string());
        let trail = [home].into_iter().chain(self.crumbs.clone());
        let items: Vec<_> = trail
            .zip(1..)
            .map(|((name, path), position)| {
                let item = format!("{SITE}{path}");
                json!({
                    "@type": "ListItem", "position": position, "name": name, "item": item,
                })
            })
            .collect();
        let schema = json!({
            "@context": "https://schema.org",
            "@type": "BreadcrumbList",
            "itemListElement": items,
        });
        let schema = schema.to_string().replace('<', "\\u003c");
        schema.replace('>', "\\u003e").replace('&', "\\u0026")
    }
}

fn crumb(name: &str, path: &str) -> (String, String) {
    (name.into(), path.into())
}

fn render(page: impl Template) -> String {
    page.render().expect("page renders")
}

#[derive(Template)]
#[template(path = "home.html")]
struct Home {
    page: Page,
    crawlers: String,
    verifiable: String,
    networks: String,
    analyzed: String,
    sites: String,
    most_blocked: Bars,
    tags: Vec<(&'static Tag, String)>,
}

pub fn home() -> String {
    let networks = CATALOG.entries.iter().map(Entry::networks);
    let verifiable: Vec<_> = networks.filter(|networks| !networks.is_empty()).collect();
    let networks = verifiable
        .iter()
        .flatten()
        .map(|(.., cidrs)| cidrs.len())
        .sum();
    let count = number(CATALOG.entries.len());

    render(Home {
        page: Page {
            path: "/".into(),
            title: "User Agent Analyzer & Crawler Database – uaid".into(),
            description: format!(
                "Parse any user agent string: browser, OS, device and bot. Verify \
                 crawler IP addresses and browse {count} bots with robots.txt stats."
            ),
            crumbs: vec![],
        },
        crawlers: count,
        verifiable: number(verifiable.len()),
        networks: number(networks),
        analyzed: number(CATALOG.robots.analyzed),
        sites: number(CATALOG.robots.sites),
        most_blocked: Bars::shares(
            "Most restricted crawlers in robots.txt",
            by_share(CATALOG.entries.iter())
                .into_iter()
                .take(10)
                .map(share_row),
        ),
        tags: TAGS
            .iter()
            .map(|tag| (tag, number(CATALOG.tag_count(tag.id))))
            .collect(),
    })
}

fn by_share<'a>(entries: impl Iterator<Item = &'a Entry>) -> Vec<&'a Entry> {
    let mut entries: Vec<_> = entries.collect();
    entries.sort_by(|left, right| right.share().total_cmp(&left.share()));
    entries
}

fn share_row(entry: &Entry) -> (String, f64, Option<String>) {
    (entry.name.clone(), entry.share(), Some(entry.page()))
}

#[derive(Template)]
#[template(path = "crawlers.html")]
struct Crawlers {
    page: Page,
    count: String,
    categories: Bars,
    years: Bars,
    groups: IndexMap<String, Vec<&'static Entry>>,
}

pub fn crawlers() -> String {
    let mut entries: Vec<_> = CATALOG.entries.iter().collect();
    entries.sort_by_key(|entry| entry.name.to_lowercase());
    let mut groups: IndexMap<String, Vec<&Entry>> = IndexMap::new();
    let mut years: BTreeMap<&str, usize> = BTreeMap::new();
    for entry in entries {
        let initial = entry
            .name
            .chars()
            .next()
            .filter(|first| first.is_alphabetic());
        let letter = initial.map_or("#".into(), |first| first.to_uppercase().to_string());
        groups.entry(letter).or_default().push(entry);
        if let Some(year) = entry.crawler.addition_date.get(..4) {
            *years.entry(year).or_default() += 1;
        }
    }
    let count = number(CATALOG.entries.len());
    let categories = TAGS.iter().map(|tag| {
        let page = format!("/tags/{}/", tag.id);
        (tag.title.into(), CATALOG.tag_count(tag.id), Some(page))
    });
    let years = years
        .into_iter()
        .map(|(year, count)| (year.into(), count, None));

    render(Crawlers {
        page: Page {
            path: "/crawlers/".into(),
            title: format!("List of {count} Crawler & Bot User Agents – uaid"),
            description: "Every known web crawler, bot and HTTP client user agent A–Z: \
                search engines, AI crawlers, SEO tools, monitoring and scanners with IPs \
                and robots.txt data."
                .into(),
            crumbs: vec![crumb("Crawlers", "/crawlers/")],
        },
        count,
        categories: Bars::counts("Crawlers per category", categories),
        years: Bars::counts("Crawlers added per year", years),
        groups,
    })
}

#[derive(Template)]
#[template(path = "tag.html")]
struct TagPage {
    page: Page,
    tag: &'static Tag,
    tags: &'static [Tag],
    count: String,
    restricted: Option<Bars>,
    token_count: String,
    tokens: Vec<&'static str>,
    is_shortened: bool,
    entries: Vec<&'static Entry>,
}

pub fn tag(id: &str) -> Option<String> {
    let tag = TAGS.iter().find(|tag| tag.id == id)?;
    let mut entries: Vec<_> = CATALOG
        .entries
        .iter()
        .filter(|entry| entry.has_tag(id))
        .collect();
    entries.sort_by_key(|entry| entry.name.to_lowercase());
    let entries = by_share(entries.into_iter());

    let restricted = entries.iter().filter(|entry| entry.share() > 0.0).take(15);
    let restricted: Vec<_> = restricted.map(|entry| share_row(entry)).collect();
    let restricted = (!restricted.is_empty())
        .then(|| Bars::shares(format!("Most restricted {}", tag.title), restricted));

    let mut tokens = uaid::agents(&[id]);
    let token_count = number(tokens.len());
    let is_shortened = tokens.len() > SHOWN_TOKENS;
    tokens.truncate(SHOWN_TOKENS);

    let (count, title) = (number(entries.len()), tag.title);
    let path = format!("/tags/{id}/");
    Some(render(TagPage {
        page: Page {
            title: format!("{title}: {count} User Agents & Bots – uaid"),
            description: format!(
                "List of {count} {} that {}: user agent strings, IP ranges and \
                 robots.txt block rates.",
                title.to_lowercase(),
                tag.purpose
            ),
            crumbs: vec![crumb("Crawlers", "/crawlers/"), crumb(title, &path)],
            path,
        },
        tag,
        tags: &TAGS,
        count,
        restricted,
        token_count,
        tokens,
        is_shortened,
        entries,
    }))
}

#[derive(Template)]
#[template(path = "crawler.html")]
struct CrawlerPage {
    page: Page,
    entry: &'static Entry,
    tags: Vec<&'static Tag>,
    share: String,
    agent_count: String,
    network_count: String,
    addresses_seen: String,
    website: Option<(&'static str, String)>,
    depends_on: Vec<(&'static str, Option<(&'static str, String)>)>,
    listed_since: String,
    instances: Vec<(&'static str, String)>,
    networks: Vec<Network>,
    sample: &'static str,
    sites: String,
    date: &'static str,
    rules: Option<Split>,
    history: Option<Lines>,
    operators: Vec<Operator>,
    similar: Vec<&'static Entry>,
}

struct Network {
    key: &'static str,
    host: Option<String>,
    count: String,
    addresses: String,
    shown: String,
    hidden: Option<String>,
}

struct Operator {
    domain: String,
    details: String,
    dns: String,
}

pub fn crawler(slug: &str) -> Option<String> {
    let entry = CATALOG.by_slug(slug)?;
    let (name, info) = (&entry.name, &entry.crawler.info);
    let instances = &entry.crawler.instances;
    let tags = info.tags.iter();
    let tags: Vec<_> = tags
        .filter_map(|own| TAGS.iter().find(|tag| tag.id == own))
        .collect();
    let networks: Vec<_> = entry.networks().into_iter().map(network).collect();
    let network_count = entry.networks().iter().map(|(.., cidrs)| cidrs.len()).sum();
    let robots = entry.stats.robots.as_ref();
    let observed = entry.stats.observed.as_ref();
    let optional = |value: usize| {
        if value == 0 {
            "–".into()
        } else {
            number(value)
        }
    };

    let mut crumbs = vec![crumb("Crawlers", "/crawlers/")];
    crumbs.extend(
        tags.first()
            .map(|tag| crumb(tag.title, &format!("/tags/{}/", tag.id))),
    );
    crumbs.push(crumb(name, &entry.page()));

    let depends_on = entry.crawler.depends_on.iter().map(|token| {
        let base = CATALOG.by_token(token);
        (
            token.as_str(),
            base.map(|base| (base.name.as_str(), base.page())),
        )
    });
    let website = info.url.as_deref();
    Some(render(CrawlerPage {
        page: Page {
            path: entry.page(),
            title: format!("{name} User Agent – Bot Info, IPs & robots.txt – uaid"),
            description: format!(
                "{name}: {}. User agent strings, IP address verification, robots.txt \
                 block rate and how to block it.",
                info.description.trim_end_matches('.')
            ),
            crumbs,
        },
        entry,
        tags,
        share: robots.map_or("–".into(), |robots| percent(robots.share)),
        agent_count: number(instances.len()),
        network_count: optional(network_count),
        addresses_seen: observed.map_or("–".into(), |seen| number(seen.ips)),
        website: website.map(|url| (url, hostname(url).unwrap_or(url.into()))),
        depends_on: depends_on.collect(),
        listed_since: entry.crawler.addition_date.replace('/', "-"),
        instances: instances
            .iter()
            .map(|agent| (agent.as_str(), details(agent)))
            .collect(),
        networks,
        sample: instances.first().map_or(entry.token, String::as_str),
        sites: number(CATALOG.robots.sites),
        date: &CATALOG.robots.date,
        rules: robots.and_then(|robots| rules(name, robots)),
        history: robots.and_then(|_| history(entry)),
        operators: operators(entry),
        similar: similar(entry),
    }))
}

fn details(user_agent: &str) -> String {
    let parsed = uaid::identify(user_agent);
    let value = |key: &str| parsed.get(key).and_then(|value| value.as_str());
    let fields = ["name", "browser", "os", "device"]
        .map(|field| joined([value(field), value(&format!("{field}_version"))], " "));
    let fields = fields
        .iter()
        .map(String::as_str)
        .filter(|field| !field.is_empty());
    fields.collect::<Vec<_>>().join(" · ")
}

fn joined<'a>(
    parts: impl IntoIterator<Item = Option<&'a str>>,
    separator: &str,
) -> String {
    let parts = parts.into_iter().flatten().filter(|part| !part.is_empty());
    parts.collect::<Vec<_>>().join(separator)
}

fn network((key, is_name, cidrs): (&'static str, bool, &[String])) -> Network {
    let addresses = cidrs
        .iter()
        .filter(|cidr| !cidr.contains(':'))
        .map(|cidr| {
            let (_, prefix) = cidr.split_once('/').unwrap_or((cidr, "32"));
            1 << (32 - prefix.parse::<u32>().expect("bundled network is valid"))
        })
        .sum();
    let hidden = cidrs.len().saturating_sub(SHOWN_NETWORKS);
    Network {
        key,
        host: (!is_name).then(|| hostname(key).unwrap_or(key.into())),
        count: number(cidrs.len()),
        addresses: number(addresses),
        shown: cidrs[..cidrs.len() - hidden].join("\n"),
        hidden: (hidden > 0).then(|| number(hidden)),
    }
}

fn rules(name: &str, robots: &Restrictions) -> Option<Split> {
    let Restrictions {
        blocked,
        partial,
        allowed,
        ..
    } = *robots;
    let parts = [
        ("Blocked", blocked),
        ("Partly", partial),
        ("Allowed", allowed),
    ];
    (blocked + partial + allowed > 0)
        .then(|| Split::new(format!("robots.txt rules for {name}"), parts))
}

fn history(entry: &Entry) -> Option<Lines> {
    let points = CATALOG.history.agents.get(entry.token)?;
    Lines::new(
        format!("Share of top sites restricting {} over time", entry.name),
        &CATALOG.history.dates,
        &[(&entry.name, points)],
    )
}

fn operators(entry: &Entry) -> Vec<Operator> {
    let suffixes = entry
        .crawler
        .info
        .rdns
        .iter()
        .map(|suffix| suffix.trim_matches('.'));
    let names = suffixes.chain(entry.domain.as_deref());
    let candidates = names.flat_map(|name| {
        let labels: Vec<_> = name.split('.').collect();
        [2, 3].map(|size| labels[labels.len().saturating_sub(size)..].join("."))
    });
    let unique: IndexSet<String> = candidates.collect();
    unique
        .into_iter()
        .filter_map(|domain| {
            let info = CATALOG.domains.get(&domain)?;
            let since = info.registered.as_ref().map(|date| format!("since {date}"));
            let registration = joined(
                [
                    info.registrant.as_deref(),
                    info.registrar.as_deref(),
                    since.as_deref(),
                ],
                ", ",
            );
            let file = |name: &str, status: Option<u16>| {
                let status = status.filter(|status| *status != 0)?;
                Some(format!(" · {name} {status}"))
            };
            let files = [
                file("robots.txt", info.robots_txt),
                file("security.txt", info.security_txt),
            ];
            let files: String = files.into_iter().flatten().collect();

            let mail = info
                .mx
                .iter()
                .flatten()
                .map(|record| format!("MX   {record}"));
            let sender = info.spf.iter().filter(|record| !record.is_empty());
            let sender = sender.map(|record| format!("SPF  {record}"));
            let dns = mail.chain(sender).collect::<Vec<_>>().join("\n");
            Some(Operator {
                domain,
                details: registration + &files,
                dns,
            })
        })
        .collect()
}

fn similar(entry: &Entry) -> Vec<&'static Entry> {
    let tag = entry.crawler.info.tags.first().map_or("", String::as_str);
    let same = CATALOG.entries.iter();
    let same = same.filter(|other| other.has_tag(tag) && other.slug != entry.slug);
    let siblings = same
        .clone()
        .filter(|other| entry.domain.is_some() && other.domain == entry.domain);

    let mut seen = IndexSet::new();
    let ranked = siblings.chain(by_share(same.clone()));
    ranked
        .filter(|other| seen.insert(&other.slug))
        .take(12)
        .collect()
}

#[derive(Template)]
#[template(path = "robots.html")]
struct RobotsPage {
    page: Page,
    robots: &'static Robots,
    block_everyone: String,
    results: Split,
    most_blocked: Bars,
    history: Option<Lines>,
    signals: Bars,
    rows: Vec<Row>,
    tags: &'static [Tag],
}

struct Row {
    token: &'static str,
    page: Option<String>,
    rules: &'static Restrictions,
    restricting: String,
}

pub fn robots() -> String {
    let robots = &CATALOG.robots;
    let mut ranked: Vec<_> = robots
        .agents
        .iter()
        .filter(|(token, _)| *token != "*")
        .collect();
    ranked.sort_by_key(|(_, rules)| Reverse(rules.blocked));
    let page_of = |token: &str| CATALOG.by_token(token).map(Entry::page);

    let top = ranked.iter().filter_map(|(token, _)| {
        let points = CATALOG.history.agents.get(*token)?;
        Some((token.as_str(), points.as_slice()))
    });
    let top: Vec<_> = top.take(5).collect();
    let most_blocked = ranked.iter().take(25);
    let most_blocked = most_blocked
        .map(|(token, rules)| (token.to_string(), rules.blocked, page_of(token)));
    let rows = ranked.iter().take(300).map(|(token, rules)| Row {
        token,
        page: page_of(token),
        rules,
        restricting: percent(
            (rules.blocked + rules.partial) as f64 / robots.analyzed as f64,
        ),
    });

    let mut signals: Vec<_> = robots
        .signals
        .iter()
        .filter(|(_, count)| **count >= 5)
        .collect();
    signals.sort_by_key(|(_, count)| Reverse(**count));
    let signals = signals
        .into_iter()
        .map(|(signal, count)| (signal.clone(), *count, None));
    let status = |name: &str| robots.status.get(name).copied().unwrap_or_default();
    let results = [
        ("Found", status("ok")),
        ("Unreachable", status("unreachable")),
        ("Missing", status("missing")),
    ];

    render(RobotsPage {
        page: Page {
            path: "/robots/".into(),
            title: "robots.txt Report: Which Bots Do Top Websites Block? – uaid".into(),
            description: format!(
                "Which crawlers the top {} websites block in robots.txt: GPTBot, CCBot, \
                 ClaudeBot and more, updated daily.",
                number(robots.sites)
            ),
            crumbs: vec![crumb("robots.txt report", "/robots/")],
        },
        robots,
        block_everyone: number(robots.agents.get("*").map_or(0, |rules| rules.blocked)),
        results: Split::new("robots.txt fetch results", results),
        most_blocked: Bars::counts("Most blocked user agents", most_blocked),
        history: Lines::new(
            "Share of top sites restricting the most blocked bots",
            &CATALOG.history.dates,
            &top,
        ),
        signals: Bars::counts("Content-Signal values", signals),
        rows: rows.collect(),
        tags: &TAGS,
    })
}

#[derive(Template)]
#[template(path = "browsers.html")]
struct Browsers {
    page: Page,
    browser_count: String,
    system_count: String,
    sample_count: String,
    browsers: Bars,
    systems: Bars,
}

pub fn browsers() -> String {
    let chart = |field: Field| {
        let families = CATALOG.families(field).iter().take(40);
        let rows = families.map(|(name, family)| {
            (
                name.clone(),
                family.samples.len(),
                Some(family_path(field, name)),
            )
        });
        Bars::counts(format!("Sample user agents per {}", field.label()), rows)
    };
    render(Browsers {
        page: Page {
            path: "/browsers/".into(),
            title: "Browser & OS User Agent Strings – uaid".into(),
            description: "User agent strings for Chrome, Safari, Firefox, Edge, Samsung \
                Internet and more browsers and operating systems, with versions and devices."
                .into(),
            crumbs: vec![crumb("Browsers", "/browsers/")],
        },
        browser_count: number(CATALOG.browsers.len()),
        system_count: number(CATALOG.systems.len()),
        sample_count: number(CATALOG.sample_count),
        browsers: chart(Field::Browser),
        systems: chart(Field::Os),
    })
}

fn family_path(field: Field, name: &str) -> String {
    format!("/{}/{}/", field.folder(), slugify(name))
}

#[derive(Template)]
#[template(path = "family.html")]
struct FamilyPage {
    page: Page,
    name: &'static str,
    kind: &'static str,
    count: String,
    tokens: Vec<&'static str>,
    samples: Vec<(String, &'static str)>,
    charts: Vec<(&'static str, Bars)>,
}

pub fn family(field: Field, slug: &str) -> Option<String> {
    let mut families = CATALOG.families(field).iter();
    let (name, family) = families.find(|(name, _)| slugify(name) == slug)?;

    let samples: IndexSet<_> = family.samples.iter().collect();
    let mut samples: Vec<_> = samples.into_iter().collect();
    samples.sort_by_key(|(version, _)| Reverse(version_numbers(version)));
    let samples = samples.into_iter().take(25);
    let samples = samples.map(|(version, sample)| (format!("{name} {version}"), *sample));

    let (other, other_label) = match field {
        Field::Browser => ("os", "Operating systems"),
        Field::Os => ("browser", "Browsers"),
    };
    let charts = [
        ("version", "Major versions"),
        (other, other_label),
        ("device", "Devices"),
        ("engine", "Engines"),
    ];
    let charts = charts.into_iter().filter_map(|(key, label)| {
        let mut counts: Vec<_> = family.counts.get(key)?.iter().collect();
        counts.sort_by_key(|(_, count)| Reverse(**count));
        let rows = counts.iter().take(12);
        let rows = rows.map(|(value, count)| (value.to_string(), **count, None));
        (counts.len() > 1 || key == "version").then(|| (label, Bars::counts(label, rows)))
    });
    let tokens = BROWSERS[field.key()]
        .iter()
        .filter(|token| token.name() == name);

    let path = family_path(field, name);
    Some(render(FamilyPage {
        page: Page {
            title: format!("{name} User Agent Strings – Latest Versions – uaid"),
            description: format!(
                "Latest {name} user agent strings with versions, devices and operating \
                 systems, and how to detect {name} from the User-Agent header."
            ),
            crumbs: vec![crumb("Browsers", "/browsers/"), crumb(name, &path)],
            path,
        },
        name,
        kind: field.label(),
        count: number(family.samples.len()),
        tokens: tokens.map(|token| token.token()).collect(),
        samples: samples.collect(),
        charts: charts.collect(),
    }))
}

fn version_numbers(version: &str) -> Vec<u64> {
    let numbers = version.split(|character: char| !character.is_ascii_digit());
    numbers
        .filter_map(|number| number.parse().ok())
        .take(4)
        .collect()
}

#[derive(Template)]
#[template(path = "not_found.html")]
struct NotFound {
    page: Page,
}

pub fn not_found() -> String {
    render(NotFound {
        page: Page {
            path: "/404.html".into(),
            title: "Not found – uaid".into(),
            description: "Page not found.".into(),
            crumbs: vec![],
        },
    })
}

pub fn paths() -> Vec<String> {
    let fixed = ["/", "/crawlers/", "/robots/", "/browsers/"].map(String::from);
    let crawlers = CATALOG.entries.iter().map(Entry::page);
    let tags = TAGS.iter().map(|tag| format!("/tags/{}/", tag.id));
    let families = [Field::Browser, Field::Os].into_iter().flat_map(|field| {
        let names = CATALOG.families(field).keys();
        names.map(move |name| family_path(field, name))
    });
    let unique: IndexSet<_> = fixed
        .into_iter()
        .chain(crawlers)
        .chain(tags)
        .chain(families)
        .collect();
    unique.into_iter().collect()
}

pub fn sitemap() -> String {
    let date = &CRAWLER_IPS.date;
    let urls: String = paths()
        .iter()
        .map(|path| {
            format!("<url><loc>{SITE}{path}</loc><lastmod>{date}</lastmod></url>")
        })
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">{urls}</urlset>\n"
    )
}
