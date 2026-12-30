# Copyright the uaid contributors
# SPDX-License-Identifier: Apache-2.0

import json
import socket
from bisect import bisect_right
from functools import lru_cache
from ipaddress import IPv4Address, IPv6Address, ip_address
from itertools import accumulate
from pathlib import Path
from string import ascii_lowercase, ascii_uppercase

data = json.loads(Path(__file__).with_name("rules.json").read_text())
bounds = {key: [*accumulate(deltas)] for key, deltas in data["networks"].items()}
keywords = (
    "bot crawl spider http .com url @ check site headless preview scan scrap fetch "
    "monitor index feed inspect resolver google- -google ptst"
).split()
not_models = tuple("mobile tablet harmonyos linux windows android opera xbox rv:".split())
separators = str.maketrans("();,+", "     ")
# unlike lower(), never changes the length, so positions fit the original text
lowercase = str.maketrans(ascii_uppercase, ascii_lowercase)
token_characters = set("abcdefghijklmnopqrstuvwxyz0123456789-_.")
rule_edges = "^/ ;()"
max_length = 4096


def trigrams(text: str) -> set[str]:
    return {text[start : start + 3] for start in range(len(text) - 2)}


def candidates(grams: set[str], index: dict[str, list[int]]) -> list[int]:
    return sorted(position for gram in grams & index.keys() for position in index[gram])


def match(user_agent: str) -> tuple[str, dict] | None:
    lowered = "^" + user_agent.translate(lowercase)
    return first_rule(lowered, trigrams(lowered))


def first_rule(lowered: str, grams: set[str]) -> tuple[str, dict] | None:
    for position in candidates(grams, data["index"]):
        parts, index = data["rules"][position]
        if parts[0] in lowered and all(part in lowered for part in parts[1:]):
            info = {key: value[:] for key, value in data["crawlers"][index].items()}
            return parts[0].strip(rule_edges), info


def guess(words: list[str]) -> str:
    names = [word for word in words if "://" not in word and "@" not in word]
    named = [word for word in names if any(key in word.lower() for key in keywords)]
    plain = [word for word in names[:1] if not word.lower().startswith("mozilla/")]
    return (named + plain + [""])[0].partition("/")[0]


def clean(version: str) -> str | None:
    version = version.partition(" ")[0].replace("_", ".")
    return version if version[:1].isdigit() else None


def product(user_agent: str, text: str, lowered: str, pattern: str) -> dict:
    found = lowered.find(pattern.translate(lowercase))
    start = max(text.rfind(" ", 0, found), text.rfind("/", 0, found)) + 1
    end = found + len(pattern)
    rest, _, version = text[end:].partition(" ")[0].partition("/")
    return {"name": user_agent[start:end] + rest, "version": clean(version)}


def is_model(name: str) -> bool:
    locale = len(name) == 5 and name[2] == "-"
    return len(name) > 2 and not locale and not name.lower().startswith(not_models)


def android_model(user_agent: str, lowered: str) -> str | None:
    tail = user_agent[lowered.find("android") :]
    end = " Build/" if " Build/" in tail else ")"
    for name in map(str.strip, tail.partition(end)[0].split(";")[1:]):
        if is_model(name):
            return name


def describe(user_agent: str, text: str, lowered: str, grams: set[str]) -> dict:
    words = text.split()
    result = {
        "bot": False,
        "urls": [word for word in words if "://" in word],
        "emails": [word for word in words if "@" in word[1:-1] and "://" not in word],
        "languages": [word for word in words if len(word) == 5 and word[2] == "-"],
    }
    for position in candidates(grams, data["browser_index"]):
        field, token, name, *fixed = data["browsers"][position]
        if field in result or token not in lowered:
            continue
        end = lowered.find(token) + len(token)
        result[field] = name
        result[f"{field}_version"] = fixed[0] if fixed else clean(text[end:])
    if "android" in lowered and "model" not in result:
        result["model"] = android_model(user_agent, lowered)
    return result


def signals(lowered: str) -> list[str]:
    found = [word for word in keywords if word in lowered]
    return found if "(" in lowered else ["no-comment", *found]


def looks_like_bot(user_agent: str | None) -> bool:
    lowered = (user_agent or "")[:max_length].translate(lowercase)
    return "(" not in lowered or any(word in lowered for word in keywords)


def is_bot(user_agent: str | None) -> bool:
    user_agent = (user_agent or "")[:max_length]
    return looks_like_bot(user_agent) or match(user_agent) is not None


@lru_cache(maxsize=4096)
def analyze(user_agent: str) -> dict:
    text, lowered = user_agent.translate(separators), user_agent.translate(lowercase)
    grams = trigrams("^" + lowered)
    result = describe(user_agent, text, lowered, grams)
    rule = first_rule("^" + lowered, grams)
    reasons = signals(lowered)
    pattern, info = rule or ("", {})
    if rule or reasons:
        if not pattern or "://" in pattern or "@" in pattern:
            pattern = guess(text.split()) or pattern
        result["bot"] = True
        result["signals"] = (["database"] if rule else []) + reasons
    if pattern:
        result |= product(user_agent, text, lowered, pattern)
    found = {key: value for key, value in result.items() if value not in (None, [])}
    return found | info


def identify(user_agent: str | None) -> dict:
    result = analyze((user_agent or "")[:max_length])
    return {
        key: value[:] if isinstance(value, list) else value
        for key, value in result.items()
    }


def normalize(ip: str) -> IPv4Address | IPv6Address:
    address = ip_address(ip)
    return getattr(address, "ipv4_mapped", None) or address


def networks(ip: str, keys: list[str] | None = None) -> list[str]:
    address = normalize(ip)
    number = int(address)
    if address.version == 6 and number < 2**32:
        return []
    keys = bounds if keys is None else keys
    return [key for key in keys if bisect_right(bounds.get(key, ()), number) % 2]


@lru_cache(maxsize=4096)
def confirmed(address: str, suffixes: tuple[str, ...]) -> bool:
    host = socket.gethostbyaddr(address)[0].lower().rstrip(".")
    if not host.endswith(suffixes):
        return False
    resolved = socket.getaddrinfo(host, None)
    return any(normalize(info[4][0]) == normalize(address) for info in resolved)


def verify(user_agent: str | None, ip: str, lookup: bool = False) -> bool:
    crawler = identify(user_agent)
    address = str(normalize(ip))
    suffixes = crawler.get("rdns", [])
    if networks(address, suffixes + crawler.get("ranges", [])):
        return True
    try:
        return lookup and bool(suffixes) and confirmed(address, tuple(suffixes))
    except (OSError, UnicodeError):
        return False


def agents(*tags: str) -> list[str]:
    wanted = set(tags)
    tokens = {parts[0].strip(rule_edges): index for parts, index in data["rules"]}
    return sorted(
        token
        for token, index in tokens.items()
        if set(token) <= token_characters
        and wanted & set(data["crawlers"][index]["tags"])
    )


def robots_txt(*tags: str, path: str = "/") -> str:
    if "\n" in path or "\r" in path:
        raise ValueError("path must be a single line")
    lines = [f"User-agent: {agent}" for agent in agents(*tags)]
    return "\n".join([*lines, f"Disallow: {path}", ""]) if lines else ""
