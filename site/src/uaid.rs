// Copyright the uaid contributors
// SPDX-License-Identifier: Apache-2.0

use aho_corasick::AhoCorasick;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};
use std::{
    cmp::Reverse,
    collections::BTreeMap,
    fs::File,
    io::BufReader,
    net::{AddrParseError, IpAddr},
    path::PathBuf,
    sync::{LazyLock, OnceLock},
};

pub const RULE_EDGES: &[char] = &['^', '/', ' ', ';', '(', ')'];
const SEPARATORS: [char; 5] = ['(', ')', ';', ',', '+'];
const MAX_LENGTH: usize = 4096;
const KEYWORDS: [&str; 22] = [
    "bot", "crawl", "spider", "http", ".com", "url", "@", "check", "site", "headless",
    "preview", "scan", "scrap", "fetch", "monitor", "index", "feed", "inspect",
    "resolver", "google-", "-google", "ptst",
];
const NOT_MODELS: [&str; 9] = [
    "mobile",
    "tablet",
    "harmonyos",
    "linux",
    "windows",
    "android",
    "opera",
    "xbox",
    "rv:",
];

pub static DIRECTORY: OnceLock<PathBuf> = OnceLock::new();
pub static CRAWLERS: LazyLock<Vec<Crawler>> = LazyLock::new(|| parse("crawlers.json"));
pub static BROWSERS: LazyLock<IndexMap<String, Vec<Token>>> =
    LazyLock::new(|| parse("browsers.json"));
pub static CRAWLER_IPS: LazyLock<CrawlerIps> =
    LazyLock::new(|| parse("crawler-ips.json"));
pub static RULES: LazyLock<Rules> = LazyLock::new(Rules::build);
pub static BOUNDS: LazyLock<IndexMap<&str, Vec<u128>>> = LazyLock::new(|| {
    let networks = CRAWLER_IPS.rdns.iter().chain(&CRAWLER_IPS.ranges);
    networks
        .map(|(key, networks)| (key.as_str(), bounds(networks)))
        .collect()
});

#[derive(Deserialize)]
pub struct Crawler {
    #[serde(rename = "match")]
    pub rules: Vec<Rule>,
    pub instances: Vec<String>,
    #[serde(default)]
    pub addition_date: String,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(flatten)]
    pub info: Info,
}

#[derive(Deserialize, Serialize)]
pub struct Info {
    pub description: String,
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rdns: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ranges: Vec<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Rule {
    One(String),
    All(Vec<String>),
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Token {
    Versioned(String, String),
    Fixed(String, String, Option<String>),
}

#[derive(Deserialize)]
pub struct CrawlerIps {
    pub date: String,
    pub rdns: IndexMap<String, Vec<String>>,
    pub ranges: IndexMap<String, Vec<String>>,
}

pub struct Rules {
    sorted: Vec<(&'static Rule, &'static Crawler)>,
    finder: AhoCorasick,
}

pub fn open(file: &str) -> BufReader<File> {
    let path = DIRECTORY.get().expect("a data directory").join(file);
    BufReader::new(File::open(path).unwrap_or_else(|error| panic!("{file}: {error}")))
}

pub fn parse<T: DeserializeOwned>(file: &str) -> T {
    serde_json::from_reader(open(file)).unwrap_or_else(|error| panic!("{file}: {error}"))
}

impl Crawler {
    pub fn token(&self) -> &str {
        self.rules[0].parts()[0].trim_matches(RULE_EDGES)
    }
}

impl Rule {
    pub fn parts(&self) -> &[String] {
        match self {
            Self::One(part) => std::slice::from_ref(part),
            Self::All(parts) => parts,
        }
    }

    fn longest(&self) -> &str {
        let longest = self.parts().iter().rev().max_by_key(|part| part.len());
        longest.expect("a rule has parts")
    }

    pub fn pattern(&self) -> &str {
        self.longest().trim_matches(RULE_EDGES)
    }
}

impl Token {
    pub fn token(&self) -> &str {
        let (Self::Versioned(token, _) | Self::Fixed(token, ..)) = self;
        token
    }

    pub fn name(&self) -> &str {
        let (Self::Versioned(_, name) | Self::Fixed(_, name, _)) = self;
        name
    }
}

impl Rules {
    fn build() -> Self {
        let rules = CRAWLERS.iter();
        let mut sorted: Vec<_> = rules
            .flat_map(|crawler| crawler.rules.iter().map(move |rule| (rule, crawler)))
            .collect();
        sorted.sort_by_key(|(rule, _)| {
            Reverse(rule.parts().iter().map(String::len).sum::<usize>())
        });
        let finder = AhoCorasick::new(sorted.iter().map(|(rule, _)| rule.longest()));
        Self {
            sorted,
            finder: finder.expect("rules are valid"),
        }
    }
}

fn first_rule(lowered: &str) -> Option<(&'static str, &'static Crawler)> {
    let lowered = format!("^{lowered}");
    let candidates = RULES.finder.find_overlapping_iter(&lowered);
    let matching =
        candidates
            .map(|found| found.pattern().as_usize())
            .filter(|position| {
                let (rule, _) = RULES.sorted[*position];
                rule.parts().iter().all(|part| lowered.contains(part))
            });
    let (rule, crawler) = RULES.sorted[matching.min()?];
    Some((rule.pattern(), crawler))
}

fn guess<'a>(words: &[&'a str]) -> &'a str {
    let is_name = |word: &&&str| !word.contains("://") && !word.contains('@');
    let names: Vec<&str> = words.iter().filter(is_name).copied().collect();
    let named = names.iter().find(|word| {
        let lowered = word.to_lowercase();
        KEYWORDS.iter().any(|keyword| lowered.contains(keyword))
    });
    let plain = names.first();
    let plain = plain.filter(|word| !word.to_lowercase().starts_with("mozilla/"));
    named.or(plain).map_or("", |word| before(word, '/'))
}

fn before(text: &str, separator: char) -> &str {
    text.split_once(separator)
        .map_or(text, |(before, _)| before)
}

fn clean(version: &str) -> Option<String> {
    let version = before(version, ' ').replace('_', ".");
    version.starts_with(char::is_numeric).then_some(version)
}

fn product(
    user_agent: &str,
    lowered: &str,
    pattern: &str,
) -> Option<[(String, Value); 2]> {
    let text = user_agent.replace(SEPARATORS, " ");
    let found = lowered.find(&pattern.to_ascii_lowercase())?;
    let start = text[..found]
        .rfind([' ', '/'])
        .map_or(0, |separator| separator + 1);
    let end = found + pattern.len();
    let word = before(&text[end..], ' ');
    let (rest, version) = word.split_once('/').unwrap_or((word, ""));
    let name = format!("{}{rest}", &user_agent[start..end]);
    Some([
        ("name".into(), name.into()),
        ("version".into(), clean(version).into()),
    ])
}

fn is_locale(word: &str) -> bool {
    word.chars().count() == 5 && word.chars().nth(2) == Some('-')
}

fn is_model(name: &str) -> bool {
    let lowered = name.to_lowercase();
    let is_other = NOT_MODELS.iter().any(|other| lowered.starts_with(other));
    name.chars().count() > 2 && !is_locale(name) && !is_other
}

fn android_model<'a>(user_agent: &'a str, lowered: &str) -> Option<&'a str> {
    let tail = &user_agent[lowered.find("android")?..];
    let end = tail
        .find(" Build/")
        .or(tail.find(')'))
        .unwrap_or(tail.len());
    let segments = tail[..end].split(';').skip(1).map(str::trim);
    segments.into_iter().find(|name| is_model(name))
}

fn describe(user_agent: &str, lowered: &str) -> Map<String, Value> {
    let text = user_agent.replace(SEPARATORS, " ");
    let words: Vec<&str> = text.split_whitespace().collect();
    let words_where = |is_wanted: fn(&str) -> bool| -> Value {
        words
            .iter()
            .copied()
            .filter(|word| is_wanted(word))
            .collect()
    };
    let mut result = Map::new();
    result.insert("bot".into(), false.into());
    result.insert("urls".into(), words_where(|word| word.contains("://")));
    result.insert("emails".into(), words_where(is_email));
    result.insert("languages".into(), words_where(is_locale));

    for (field, tokens) in BROWSERS.iter() {
        let found = tokens.iter().find_map(|token| {
            Some((token, lowered.find(token.token())? + token.token().len()))
        });
        let Some((token, end)) = found else {
            continue;
        };
        let version = match token {
            Token::Versioned(..) => clean(&text[end..]),
            Token::Fixed(.., version) => version.clone(),
        };
        result.insert(field.clone(), token.name().into());
        result.insert(format!("{field}_version"), version.into());
    }
    if lowered.contains("android") && !result.contains_key("model") {
        result.insert("model".into(), android_model(user_agent, lowered).into());
    }
    result
}

fn is_email(word: &str) -> bool {
    let mut inner = word.chars();
    inner.next();
    inner.next_back();
    inner.as_str().contains('@') && !word.contains("://")
}

fn signals(lowered: &str) -> Vec<&'static str> {
    let no_comment = (!lowered.contains('(')).then_some("no-comment");
    let found = KEYWORDS
        .into_iter()
        .filter(|keyword| lowered.contains(keyword));
    no_comment.into_iter().chain(found).collect()
}

fn shorten(user_agent: &str) -> &str {
    let end = user_agent.char_indices().nth(MAX_LENGTH);
    end.map_or(user_agent, |(end, _)| &user_agent[..end])
}

pub fn find(user_agent: &str) -> Option<(&'static str, &'static Crawler)> {
    first_rule(&shorten(user_agent).to_ascii_lowercase())
}

pub fn identify(user_agent: &str) -> Map<String, Value> {
    let user_agent = shorten(user_agent);
    let lowered = user_agent.to_ascii_lowercase();
    let mut result = describe(user_agent, &lowered);
    let rule = first_rule(&lowered);
    let mut reasons = signals(&lowered);

    if rule.is_some() || !reasons.is_empty() {
        let text = user_agent.replace(SEPARATORS, " ");
        let guessed = || guess(&text.split_whitespace().collect::<Vec<_>>());
        let ruled = rule.map_or("", |(pattern, _)| pattern);
        let is_contact = ruled.contains("://") || ruled.contains('@');
        let guessed = if ruled.is_empty() || is_contact {
            guessed()
        } else {
            ""
        };
        let pattern = if guessed.is_empty() { ruled } else { guessed };
        if rule.is_some() {
            reasons.insert(0, "database");
        }
        result.insert("bot".into(), true.into());
        result.insert("signals".into(), reasons.into());
        if !pattern.is_empty() {
            result.extend(product(user_agent, &lowered, pattern).into_iter().flatten());
        }
    }

    result.retain(|_, value| !value.is_null() && *value != json!([]));
    if let Some((_, crawler)) = rule
        && let Value::Object(info) = json!(crawler.info)
    {
        result.extend(info);
    }
    result
}

fn number(address: IpAddr) -> u128 {
    match address {
        IpAddr::V4(address) => address.to_bits().into(),
        IpAddr::V6(address) => address.to_bits(),
    }
}

fn span(network: &str) -> (u128, u128) {
    let (address, prefix) = network.split_once('/').unwrap_or((network, ""));
    let address: IpAddr = address.parse().expect("network is valid");
    let bits = if address.is_ipv4() { 32 } else { 128 };
    let host_bits = bits - prefix.parse().unwrap_or(bits);
    let last = number(address) | u128::MAX.checked_shr(128 - host_bits).unwrap_or(0);
    (number(address), last + 1)
}

fn bounds(networks: &[String]) -> Vec<u128> {
    let mut spans: Vec<_> = networks.iter().map(|network| span(network)).collect();
    spans.sort_unstable();
    let mut bounds: Vec<u128> = Vec::new();
    for (start, end) in spans {
        match bounds.last_mut() {
            Some(last) if start <= *last => *last = end.max(*last),
            _ => bounds.extend([start, end]),
        }
    }
    bounds
}

pub fn networks(ip: &str) -> Result<Vec<&'static str>, AddrParseError> {
    let address = ip.parse::<IpAddr>()?.to_canonical();
    let number = number(address);
    if address.is_ipv6() && number <= u32::MAX.into() {
        return Ok(Vec::new());
    }
    let holding = BOUNDS
        .iter()
        .filter(|(_, bounds)| bounds.partition_point(|bound| *bound <= number) % 2 == 1);
    Ok(holding.map(|(key, _)| *key).collect())
}

pub fn verify(user_agent: &str, ip: &str) -> Result<bool, AddrParseError> {
    let networks = networks(ip)?;
    Ok(find(user_agent).is_some_and(|(_, Crawler { info, .. })| {
        let mut own = info.rdns.iter().chain(&info.ranges);
        own.any(|key| networks.contains(&key.as_str()))
    }))
}

pub fn agents(tags: &[&str]) -> Vec<&'static str> {
    let is_token = |token: &str| {
        token
            .bytes()
            .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.'))
    };
    let rules = RULES.sorted.iter();
    let tokens: BTreeMap<_, _> = rules
        .map(|(rule, crawler)| (rule.pattern(), crawler))
        .collect();
    tokens
        .into_iter()
        .filter(|(token, _)| is_token(token))
        .filter(|(_, crawler)| {
            crawler
                .info
                .tags
                .iter()
                .any(|tag| tags.contains(&tag.as_str()))
        })
        .map(|(token, _)| token)
        .collect()
}

pub fn robots_txt(tags: &[&str], path: &str) -> Result<String, &'static str> {
    if path.contains(['\n', '\r']) {
        return Err("path must be a single line");
    }
    let agents = agents(tags);
    if agents.is_empty() {
        return Ok(String::new());
    }
    let lines: String = agents
        .iter()
        .map(|agent| format!("User-agent: {agent}\n"))
        .collect();
    Ok(format!("{lines}Disallow: {path}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOGLEBOT: &str =
        "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)";

    #[test]
    fn identifies_crawlers_and_browsers() {
        crate::load("data");
        let bot = identify(GOOGLEBOT);
        assert_eq!(
            (&bot["name"], &bot["version"]),
            (&json!("Googlebot"), &json!("2.1"))
        );
        assert_eq!(bot["signals"], json!(["database", "bot", "http", ".com"]));

        let firefox =
            "Mozilla/5.0 (Windows NT 10.0; rv:128.0) Gecko/20100101 Firefox/128.0";
        let browser = identify(firefox);
        assert_eq!(browser["bot"], false);
        assert_eq!(browser["browser"], "Firefox");
        assert_eq!(browser["browser_version"], "128.0");
        let cut = identify("Mozilla/5.0 (Linux; Android 14; SM-S918B");
        assert_eq!(cut["model"], "SM-S918B");
        let glama = identify("Glama/1.0 (+https://glama.ai/bot)");
        assert_eq!(
            (&glama["name"], &glama["version"]),
            (&json!("Glama"), &json!("1.0"))
        );
        assert_eq!(
            identify(""),
            *json!({"bot": true, "signals": ["no-comment"]})
                .as_object()
                .unwrap()
        );
    }

    #[test]
    fn every_instance_finds_its_crawler() {
        crate::load("data");
        for crawler in CRAWLERS.iter() {
            for instance in &crawler.instances {
                let (_, found) = find(instance).expect(instance);
                assert!(std::ptr::eq(found, crawler), "{instance}");
            }
        }
    }

    #[test]
    fn verifies_ips() {
        crate::load("data");
        assert_eq!(verify(GOOGLEBOT, "66.249.66.1"), Ok(true));
        assert_eq!(verify(GOOGLEBOT, "::ffff:66.249.66.1"), Ok(true));
        assert_eq!(verify(GOOGLEBOT, "::66.249.66.1"), Ok(false));
        assert_eq!(verify(GOOGLEBOT, "192.0.2.1"), Ok(false));
        assert!(verify(GOOGLEBOT, "not an ip").is_err());
    }

    #[test]
    fn writes_robots_txt() {
        crate::load("data");
        let robots = robots_txt(&["ai-crawler"], "/").unwrap();
        assert!(robots.contains("User-agent: gptbot\n"));
        assert!(robots.ends_with("Disallow: /\n"));
        assert_eq!(robots_txt(&[], "/"), Ok(String::new()));
        assert!(robots_txt(&["seo"], "/\n").is_err());
    }
}
