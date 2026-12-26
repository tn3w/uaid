// Copyright the uaid contributors
// SPDX-License-Identifier: Apache-2.0

use crate::uaid::{self, CRAWLER_IPS, CRAWLERS, Crawler, RULE_EDGES, open, parse};
use indexmap::{IndexMap, IndexSet};
use serde::{
    Deserialize, Deserializer,
    de::{IgnoredAny, MapAccess, Visitor},
};
use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
    fmt,
    io::BufRead,
    sync::LazyLock,
};

const SHOWN_SAMPLES: usize = 25;

pub static CATALOG: LazyLock<Catalog> = LazyLock::new(Catalog::load);

pub struct Tag {
    pub id: &'static str,
    pub title: &'static str,
    pub purpose: &'static str,
}

pub const TAGS: [Tag; 13] = [
    tag(
        "search-engine",
        "Search engine crawlers",
        "index pages for web search results",
    ),
    tag(
        "ai-crawler",
        "AI crawlers",
        "collect pages to train AI models or build AI indexes",
    ),
    tag(
        "ai-fetcher",
        "AI fetchers",
        "fetch pages on demand for AI assistants and agents",
    ),
    tag(
        "seo",
        "SEO crawlers",
        "audit backlinks, rankings and on-page SEO",
    ),
    tag(
        "monitoring",
        "Monitoring bots",
        "check uptime, performance and page changes",
    ),
    tag(
        "http-library",
        "HTTP libraries",
        "are HTTP clients and command-line tools",
    ),
    tag(
        "scanner",
        "Security scanners",
        "probe sites for vulnerabilities and open services",
    ),
    tag("feed-reader", "Feed readers", "poll RSS and Atom feeds"),
    tag(
        "social-preview",
        "Social preview bots",
        "build link previews for chats and posts",
    ),
    tag(
        "advertising",
        "Advertising bots",
        "check pages for ad placement and ad quality",
    ),
    tag(
        "academic",
        "Academic crawlers",
        "collect data for research projects",
    ),
    tag(
        "archiver",
        "Web archivers",
        "preserve pages for archives such as the Wayback Machine",
    ),
    tag(
        "browser-automation",
        "Browser automation",
        "drive headless or remote-controlled browsers",
    ),
];

const fn tag(id: &'static str, title: &'static str, purpose: &'static str) -> Tag {
    Tag { id, title, purpose }
}

pub struct Entry {
    pub crawler: &'static Crawler,
    pub slug: String,
    pub token: &'static str,
    pub name: String,
    pub domain: Option<String>,
    pub stats: Stats,
}

#[derive(Clone, Default, Deserialize)]
pub struct Stats {
    pub url_status: Option<u16>,
    pub observed: Option<Observed>,
    pub robots: Option<Restrictions>,
}

#[derive(Clone, Deserialize)]
pub struct Observed {
    pub ips: usize,
    pub requests: usize,
    #[serde(default)]
    pub robots_txt: usize,
    #[serde(default)]
    pub verified: usize,
    pub first_seen: String,
    pub last_seen: String,
}

#[derive(Clone, Default, Deserialize)]
pub struct Restrictions {
    pub blocked: usize,
    pub partial: usize,
    pub allowed: usize,
    pub delay: usize,
    #[serde(default)]
    pub share: f64,
}

#[derive(Deserialize)]
pub struct Domain {
    pub robots_txt: Option<u16>,
    pub security_txt: Option<u16>,
    pub mx: Option<Vec<String>>,
    pub spf: Option<String>,
    pub registered: Option<String>,
    pub registrar: Option<String>,
    pub registrant: Option<String>,
}

#[derive(Deserialize)]
struct CrawlerInfo {
    crawlers: HashMap<String, Stats>,
    domains: HashMap<String, Domain>,
}

#[derive(Deserialize)]
pub struct Robots {
    pub date: String,
    pub sites: usize,
    pub analyzed: usize,
    pub sitemaps: usize,
    pub status: HashMap<String, usize>,
    pub signals: IndexMap<String, usize>,
    pub agents: IndexMap<String, Restrictions>,
}

type Shares = HashMap<String, Box<[Option<f32>]>>;

#[derive(Deserialize)]
pub struct History {
    pub dates: Vec<String>,
    #[serde(deserialize_with = "shares_of_crawlers")]
    pub agents: Shares,
}

struct SharesOfCrawlers;

impl<'de> Visitor<'de> for SharesOfCrawlers {
    type Value = Shares;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("shares by user agent")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Shares, M::Error> {
        let tokens: HashSet<_> = CRAWLERS.iter().map(Crawler::token).collect();
        let mut shares = Shares::new();
        while let Some(agent) = map.next_key::<String>()? {
            if tokens.contains(agent.as_str()) {
                shares.insert(agent, map.next_value()?);
            } else {
                map.next_value::<IgnoredAny>()?;
            }
        }
        Ok(shares)
    }
}

fn shares_of_crawlers<'de, D: Deserializer<'de>>(source: D) -> Result<Shares, D::Error> {
    source.deserialize_map(SharesOfCrawlers)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Field {
    Browser,
    Os,
}

#[derive(Default)]
pub struct Family {
    pub count: usize,
    pub newest: Vec<(String, String)>,
    pub counts: HashMap<&'static str, IndexMap<String, usize>>,
}

pub type Families = IndexMap<String, Family>;

pub struct Catalog {
    pub entries: Vec<Entry>,
    pub domains: HashMap<String, Domain>,
    pub robots: Robots,
    pub history: History,
    pub browsers: Families,
    pub systems: Families,
    pub sample_count: usize,
    by_slug: HashMap<String, usize>,
    by_token: HashMap<&'static str, usize>,
    by_pattern: HashMap<&'static str, usize>,
    by_network: HashMap<&'static str, Vec<usize>>,
}

impl Field {
    pub fn key(self) -> &'static str {
        match self {
            Self::Browser => "browser",
            Self::Os => "os",
        }
    }

    pub fn folder(self) -> &'static str {
        match self {
            Self::Browser => "browsers",
            Self::Os => "os",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Browser => "browser",
            Self::Os => "operating system",
        }
    }
}

impl Entry {
    pub fn page(&self) -> String {
        format!("/crawlers/{}/", self.slug)
    }

    pub fn share(&self) -> f64 {
        self.stats
            .robots
            .as_ref()
            .map_or(0.0, |robots| robots.share)
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.crawler.info.tags.iter().any(|own| own == tag)
    }

    pub fn networks(&self) -> Vec<(&'static str, bool, &'static [String])> {
        let info = &self.crawler.info;
        let names = info.rdns.iter().map(|key| (key, true, &CRAWLER_IPS.rdns));
        let ranges = info
            .ranges
            .iter()
            .map(|key| (key, false, &CRAWLER_IPS.ranges));
        names
            .chain(ranges)
            .map(|(key, is_name, networks)| {
                let networks = networks.get(key).map_or(&[][..], Vec::as_slice);
                (key.as_str(), is_name, networks)
            })
            .collect()
    }
}

impl Catalog {
    fn load() -> Self {
        let (sample_count, [browsers, systems]) = families();
        let mut info: CrawlerInfo = parse("crawler-info.json");
        let entries = entries(&mut info.crawlers);

        let mut catalog = Self {
            domains: info.domains,
            robots: parse("robots-today.json"),
            history: parse("robots-history.json"),
            browsers,
            systems,
            sample_count,
            by_slug: HashMap::new(),
            by_token: HashMap::new(),
            by_pattern: HashMap::new(),
            by_network: HashMap::new(),
            entries,
        };
        catalog.index();
        catalog
    }

    fn index(&mut self) {
        for (index, entry) in self.entries.iter().enumerate() {
            self.by_slug.insert(entry.slug.clone(), index);
            self.by_token.entry(entry.token).or_insert(index);
            for rule in &entry.crawler.rules {
                let pattern = rule.pattern();
                self.by_pattern.entry(pattern).or_insert(index);
            }
            for (key, ..) in entry.networks() {
                self.by_network.entry(key).or_default().push(index);
            }
        }
    }

    pub fn by_slug(&self, slug: &str) -> Option<&Entry> {
        Some(&self.entries[*self.by_slug.get(slug)?])
    }

    pub fn by_token(&self, token: &str) -> Option<&Entry> {
        Some(&self.entries[*self.by_token.get(token)?])
    }

    pub fn by_pattern(&self, pattern: &str) -> Option<&Entry> {
        Some(&self.entries[*self.by_pattern.get(pattern)?])
    }

    pub fn crawlers_in(&self, networks: &[&str]) -> Vec<&Entry> {
        let found = networks.iter().filter_map(|key| self.by_network.get(key));
        let unique: IndexSet<usize> = found.flatten().copied().collect();
        unique
            .into_iter()
            .map(|index| &self.entries[index])
            .collect()
    }

    pub fn families(&self, field: Field) -> &Families {
        match field {
            Field::Browser => &self.browsers,
            Field::Os => &self.systems,
        }
    }

    pub fn tag_count(&self, tag: &str) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.has_tag(tag))
            .count()
    }
}

impl Family {
    fn add(&mut self, version: &str, sample: &str) {
        self.count += 1;
        let order = Reverse(version_numbers(version));
        let position = self
            .newest
            .partition_point(|(other, _)| Reverse(version_numbers(other)) <= order);
        let sample = (version.to_string(), sample.to_string());
        if position < SHOWN_SAMPLES && !self.newest.contains(&sample) {
            self.newest.insert(position, sample);
            self.newest.truncate(SHOWN_SAMPLES);
        }
    }
}

fn version_numbers(version: &str) -> Vec<u64> {
    let numbers = version.split(|character: char| !character.is_ascii_digit());
    numbers
        .filter_map(|number| number.parse().ok())
        .take(4)
        .collect()
}

fn entries(stats: &mut HashMap<String, Stats>) -> Vec<Entry> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut entries = Vec::new();
    for crawler in CRAWLERS.iter() {
        let parts = crawler.rules[0].parts();
        let token = crawler.token();
        let mut slug = slugify(token);
        let count = seen.entry(slug.clone()).or_default();
        *count += 1;
        if *count > 1 {
            slug = format!("{slug}-{count}");
        }
        entries.push(Entry {
            crawler,
            slug,
            token,
            name: display_name(token, &crawler.instances),
            domain: domain(crawler),
            stats: stats.get(&parts.join(" + ")).cloned().unwrap_or_default(),
        });
    }
    entries
}

fn families() -> (usize, [Families; 2]) {
    let mut sample_count = 0;
    let mut found = [Families::new(), Families::new()];
    let files = ["browsers.txt", "modern_browsers.txt"];
    for line in files.into_iter().flat_map(|file| open(file).lines()) {
        let line = line.expect("samples are text");
        let sample = line.trim();
        sample_count += 1;
        let parsed = uaid::identify(sample);
        if parsed["bot"] == true {
            continue;
        }
        let value = |key: &str| parsed.get(key).and_then(|value| value.as_str());
        for (field, families) in [Field::Browser, Field::Os].into_iter().zip(&mut found) {
            let Some(name) = value(field.key()) else {
                continue;
            };
            let version = value(&format!("{}_version", field.key()));
            let family = families.entry(name.into()).or_default();
            family.add(version.unwrap_or_default(), sample);

            let major = version.unwrap_or("Unknown").split('.').next();
            let counted = ["browser", "engine", "os", "device"];
            let counted = counted.map(|key| (key, value(key).unwrap_or("Unknown")));
            for (key, value) in counted.into_iter().chain([("version", major.unwrap())]) {
                let counts = family.counts.entry(key).or_default();
                *counts.entry(value.into()).or_default() += 1;
            }
        }
    }
    for families in &mut found {
        families.sort_by(|_, left, _, right| right.count.cmp(&left.count));
    }
    (sample_count, found)
}

pub fn slugify(text: &str) -> String {
    let lowered = text.to_lowercase();
    let is_word =
        |character: char| character.is_ascii_lowercase() || character.is_ascii_digit();
    let words: Vec<&str> = lowered
        .split(|character| !is_word(character))
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() {
        "unnamed".into()
    } else {
        words.join("-")
    }
}

fn display_name(token: &str, instances: &[String]) -> String {
    let names: Vec<&str> = instances
        .iter()
        .filter_map(|instance| {
            let found = instance.to_ascii_lowercase().find(token)?;
            Some(instance[found..found + token.len()].trim_matches(RULE_EDGES))
        })
        .collect();
    let is_lower = |name: &str| {
        name.chars().any(char::is_lowercase) && !name.chars().any(char::is_uppercase)
    };
    let capitalized = names.iter().find(|name| !is_lower(name));
    capitalized
        .or(names.first())
        .copied()
        .unwrap_or(token)
        .to_string()
}

fn domain(crawler: &Crawler) -> Option<String> {
    let website = crawler.info.url.as_deref().and_then(hostname);
    let in_user_agent = || {
        crawler.instances.iter().find_map(|instance| {
            let parsed = uaid::identify(instance);
            let urls = parsed.get("urls")?.as_array()?;
            urls.iter().find_map(|url| hostname(url.as_str()?))
        })
    };
    let in_names = || {
        let suffix = crawler.info.rdns.first()?;
        Some(suffix.trim_matches('.').to_string())
    };
    website.or_else(in_user_agent).or_else(in_names)
}

pub fn hostname(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let is_scheme = scheme.starts_with(|first: char| first.is_ascii_alphabetic())
        && scheme.chars().all(|character| {
            character.is_ascii_alphanumeric() || "+-.".contains(character)
        });
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority
        .rsplit('@')
        .next()?
        .split(':')
        .next()?
        .to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    (is_scheme && !host.is_empty()).then(|| host.to_string())
}
