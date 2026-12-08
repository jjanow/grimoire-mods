#!/usr/bin/env python3
"""Fetch public community posts about Grimoire into one JSON-lines file.

Sources: Steam discussions (all subforums plus announcement comments), Steam
user reviews (community review pages) and the GOG forum board.  Every page is
cached under data/scrape/ in the repo root; cached pages are not fetched again,
except forum index pages and the tail of threads whose reply count changed, so a
rerun picks up new posts.  The output (data/posts.jsonl, gitignored) is rebuilt from
the cache on every run.

Usage: see tools/scrape/README.md.
"""

import argparse
import fcntl
import hashlib
import json
import math
import random
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

from bs4 import BeautifulSoup

ROOT = Path(__file__).resolve().parents[2]
CACHE = ROOT / "data" / "scrape"
OUT = ROOT / "data" / "posts.jsonl"

USER_AGENT = "Mozilla/5.0 (X11; Linux x86_64) research-fetcher"
MIN_INTERVAL = 6.0          # seconds between requests to one host ...
JITTER = 3.0                # ... plus a random 0-3 s
BACKOFF = (60, 180, 300)    # seconds to wait after a 5xx, network error or bad page
MAX_HOST_FAILURES = 3       # failures in a row before a host is given up for the run
# Pages that mean "you look like a bot": the host is left alone for the rest of the run.
CHALLENGE = re.compile(r"Just a moment\.\.\.|cf-challenge|challenge-platform|cf-turnstile|"
                       r"One more step|Attention Required|complete the security check", re.I)

SINCE = "2017-08-04"        # Steam release day; earlier posts are dropped
APP = "650670"
STEAM = "https://steamcommunity.com"
STEAM_PER_PAGE = 15
GOG_BOARD = "https://www.gog.com/forum/grimoire_heralds_of_the_winged_exemplar"


def log(*a):
    print(*a, file=sys.stderr, flush=True)


class Fetcher:
    """Polite page fetcher with a disk cache.

    One request at a time per host, MIN_INTERVAL plus jitter apart.  A 429, a 403
    or a challenge/CAPTCHA page stops all fetching from that host for this run;
    5xx and network errors back off and give up on the host after
    MAX_HOST_FAILURES in a row.  A lock file per host keeps two fetch processes
    from hitting the same host at once."""

    def __init__(self, offline=False):
        self.offline = offline
        self.last = {}
        self.requests = 0
        self.failures = []
        self.stopped = {}       # host -> reason
        self.fails_in_row = {}
        self.locks = {}

    def path(self, url):
        host = urllib.parse.urlsplit(url).netloc
        return CACHE / host / (hashlib.sha1(url.encode()).hexdigest() + ".html")

    def cached(self, url):
        return self.path(url).exists()

    def lock(self, host):
        if host in self.locks:
            return True
        d = CACHE / "locks"
        d.mkdir(parents=True, exist_ok=True)
        fh = open(d / f"{host}.lock", "w")
        try:
            fcntl.flock(fh, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError:
            fh.close()
            return False
        self.locks[host] = fh
        return True

    def stop_host(self, host, reason):
        if host not in self.stopped:
            self.stopped[host] = reason
            log(f"  STOP {host}: {reason}; no more requests to it this run")

    def get(self, url, valid, refresh=False):
        """Return page text, from cache unless refresh.  `valid(text)` must accept
        the page before it is cached (keeps challenge/outage pages out)."""
        p = self.path(url)
        cached = p.read_text(encoding="utf-8") if p.exists() else None
        if cached is not None and (not refresh or self.offline):
            return cached
        host = urllib.parse.urlsplit(url).netloc
        if self.offline or host in self.stopped:
            return cached
        if not self.lock(host):
            self.stop_host(host, "another fetch process is using this host")
            return cached
        status = None
        for attempt in range(len(BACKOFF) + 1):
            wait = self.last.get(host, 0) + MIN_INTERVAL + random.uniform(0, JITTER) - time.time()
            if wait > 0:
                time.sleep(wait)
            self.requests += 1
            status, text = None, ""
            try:
                req = urllib.request.Request(url, headers={
                    "User-Agent": USER_AGENT, "Accept-Language": "en-US,en;q=0.8"})
                with urllib.request.urlopen(req, timeout=60) as r:
                    status = r.status
                    text = r.read().decode("utf-8", "replace")
            except urllib.error.HTTPError as e:
                status = e.code
                try:
                    text = e.read().decode("utf-8", "replace")
                except OSError:
                    text = ""
            except (urllib.error.URLError, TimeoutError, ConnectionError, OSError) as e:
                status = str(e)
            self.last[host] = time.time()
            if status == 200 and valid(text):
                self.fails_in_row[host] = 0
                p.parent.mkdir(parents=True, exist_ok=True)
                p.write_text(text, encoding="utf-8")
                return text
            if status in (404, 410):
                break
            if status == 200 and (host == "web.archive.org" or not CHALLENGE.search(text)):
                # The host answered; the page itself is unusable (e.g. a Wayback capture of a
                # challenge page). Retrying won't change it and it says nothing about the host.
                break
            if status in (429, 403) or CHALLENGE.search(text):
                self.stop_host(host, f"throttled or challenged (HTTP {status})")
                break
            self.fails_in_row[host] = self.fails_in_row.get(host, 0) + 1
            if self.fails_in_row[host] >= MAX_HOST_FAILURES:
                self.stop_host(host, f"{MAX_HOST_FAILURES} failures in a row (last: {status})")
                break
            if attempt < len(BACKOFF):
                log(f"  retry in {BACKOFF[attempt]}s ({status}): {url}")
                time.sleep(BACKOFF[attempt])
        log(f"  FAILED ({status}): {url}")
        self.failures.append((url, str(status)))
        return cached


def soup(text):
    return BeautifulSoup(text, "lxml")


def clean_text(node, quote_sel):
    """Post text without quoted blocks of other posts."""
    for q in node.select(quote_sel):
        q.decompose()
    for br in node.find_all("br"):
        br.replace_with("\n")
    text = node.get_text("")
    text = re.sub(r"[ \t\r\f\v]+", " ", text)
    text = re.sub(r"\n\s*\n+", "\n\n", text)
    return text.strip()


def iso(ts):
    return datetime.fromtimestamp(int(ts), timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


# ---------------------------------------------------------------- Steam forums

def steam_valid_index(t):
    return "forum_paging_summary" in t or "forum_topic" in t


def steam_valid_thread(t):
    return "commentthread_comment" in t or "forum_op" in t or "eventcomments" in t


def steam_subforums(f):
    """(label, list url) for each discussion subforum plus announcement comments."""
    base = f"{STEAM}/app/{APP}/discussions/"
    text = f.get(base, steam_valid_index, refresh=True)
    found = {}
    if text:
        for a in soup(text).select("a[href]"):
            h = a["href"]
            m = re.match(rf"{re.escape(STEAM)}/app/{APP}/(discussions/\d+|eventcomments)/?$", h)
            if m:
                found.setdefault(m.group(1), a.get_text(" ", strip=True) or m.group(1))
    found.setdefault("eventcomments", "Events & Announcements")
    return [(label, f"{STEAM}/app/{APP}/{key}/") for key, label in found.items()]


def steam_topics(f, list_url):
    topics = []
    page, pages = 1, 1
    while page <= pages:
        url = list_url if page == 1 else f"{list_url}?fp={page}"
        text = f.get(url, steam_valid_index, refresh=True)
        if not text:
            break
        s = soup(text)
        tot = s.select_one("[id$=_pagetotal]")
        if tot:
            n = int(tot.get_text(strip=True).replace(",", ""))
            pages = max(1, math.ceil(n / STEAM_PER_PAGE))
        else:
            m = re.search(r"of\s+([\d,]+)\s+active topics", s.get_text(" "))
            if m:
                pages = max(1, math.ceil(int(m.group(1).replace(",", "")) / STEAM_PER_PAGE))
        for t in s.select(".forum_topic"):
            a = t.select_one("a.forum_topic_overlay")
            if not a:
                continue
            rc = t.select_one(".forum_topic_reply_count")
            replies = int(re.sub(r"\D", "", rc.get_text()) or 0) if rc else 0
            name = t.select_one(".forum_topic_name")
            label = name.select_one(".forum_topic_label") if name else None
            if label:
                label.decompose()
            topics.append({"url": a["href"].split("?")[0],
                           "title": name.get_text(" ", strip=True) if name else "",
                           "replies": replies})
        page += 1
    return topics, (n if tot else None)


def steam_thread(f, topic, state, source):
    """Yield post dicts of one thread; refetch the tail if the reply count moved."""
    url = topic["url"]
    known = state.get(url)
    changed = known is not None and known.get("replies") != topic["replies"]
    first = f.get(url, steam_valid_thread, refresh=changed)
    if not first:
        return
    s = soup(first)
    m = re.search(r"of\s+([\d,]+)\s+comments", s.get_text(" "))
    total = int(m.group(1).replace(",", "")) if m else len(s.select(".commentthread_comment"))
    pages = max(1, math.ceil(total / STEAM_PER_PAGE))
    old_pages = known.get("pages", 1) if known else 1
    state[url] = {"replies": topic["replies"], "pages": pages}
    title = topic["title"] or (s.select_one(".topic").get_text(" ", strip=True)
                               if s.select_one(".topic") else "")
    seen = 0
    op = s.select_one(".forum_op")
    if op:
        body = op.select_one(".content")
        author = op.select_one(".forum_op_author")
        dev = bool(op.select_one(".commentthread_author_developer"))
        date = op.select_one("[data-timestamp]")
        yield {"source": source, "thread": url, "thread_title": title, "url": url,
               "id": "op", "date": iso(date["data-timestamp"]) if date else None,
               "author": author.get_text(" ", strip=True) if author else None,
               "developer": dev,
               "text": clean_text(body, "blockquote") if body else ""}
    for page in range(1, pages + 1):
        if page == 1:
            text = first
        else:
            purl = f"{url}?ctp={page}"
            text = f.get(purl, steam_valid_thread, refresh=changed and page >= old_pages)
            if not text:
                continue
        for c in soup(text).select(".commentthread_comment"):
            cid = (c.get("id") or "").replace("comment_", "")
            a = c.select_one(".commentthread_author_link")
            date = c.select_one(".commentthread_comment_timestamp[data-timestamp]")
            body = c.select_one(".commentthread_comment_text")
            if not body:
                continue
            seen += 1
            yield {"source": source, "thread": url, "thread_title": title,
                   "url": f"{url}#c{cid}", "id": cid,
                   "date": iso(date["data-timestamp"]) if date else None,
                   "author": a.get_text(" ", strip=True) if a else None,
                   "developer": bool(c.select_one(".commentthread_author_developer")),
                   "text": clean_text(body, "blockquote")}
    if seen != total:
        log(f"  note: {seen}/{total} comments parsed: {url}")


def run_steam(f, state, limit=None):
    for label, list_url in steam_subforums(f):
        if "tradingforum" in list_url:
            continue
        source = "steam-announcements" if "eventcomments" in list_url else "steam"
        topics, total = steam_topics(f, list_url)
        log(f"{label}: {len(topics)} topics listed (site says {total})")
        for i, t in enumerate(topics[:limit] if limit else topics):
            if i % 25 == 0:
                log(f"  {label} {i}/{len(topics)} ({f.requests} requests)")
            yield from steam_thread(f, t, state, source)
        state.save()


# ---------------------------------------------------------------- Steam reviews

REVIEWS_URL = (f"{STEAM}/app/{APP}/homecontent/?userreviewscursor={{cursor}}"
               "&userreviewsoffset={offset}&p={page}&workshopitemspage={page}"
               "&readytouseitemspage={page}&mtxitemspage={page}&itemspage={page}"
               "&screenshotspage={page}&videospage={page}&artpage={page}"
               "&allguidepage={page}&webguidepage={page}&integratedguidepage={page}"
               "&discussionspage={page}&numperpage=10&browsefilter=mostrecent"
               "&l=english&appHubSubSection=10&filterLanguage=english&searchText="
               "&maxInappropriateScore=100")


def review_date(text, fetched_year):
    m = re.search(r"Posted:\s*([A-Za-z]+ \d{1,2})(?:,\s*(\d{4}))?", text)
    if not m:
        return None
    year = m.group(2) or str(fetched_year)
    try:
        return datetime.strptime(f"{m.group(1)} {year}", "%B %d %Y").strftime("%Y-%m-%d")
    except ValueError:
        return None


def run_reviews(f, state):
    st = state
    seen_before = set(st.get("ids", []))
    complete = st.get("complete", False)
    ids, cursor, offset, page = [], "*", 0, 1
    year = datetime.now().year
    while True:
        url = REVIEWS_URL.format(cursor=urllib.parse.quote(cursor, safe=""),
                                 offset=offset, page=page)
        # Past the last review the hub answers with a near-empty page: that ends the list.
        text = f.get(url, lambda t: "apphub_Card" in t or len(t.strip()) < 2000, refresh=(page == 1))
        if not text:
            break
        s = soup(text)
        cards = s.select(".apphub_Card")
        new = 0
        for c in cards:
            link = c.get("data-modal-content-url") or ""
            rid = link.rstrip("/")
            ids.append(rid)
            if rid not in seen_before:
                new += 1
            body = c.select_one(".apphub_CardTextContent")
            date = review_date(body.get_text(" ", strip=True), year) if body else None
            for d in (body.select(".date_posted, .early_access_review, .received_compensation")
                      if body else []):
                d.decompose()
            title = c.select_one(".title")
            hours = c.select_one(".hours")
            author = c.select_one(".apphub_CardContentAuthorName")
            verdict = title.get_text(strip=True) if title else ""
            yield {"source": "steam-reviews", "thread": "reviews",
                   "thread_title": f"{verdict} ({hours.get_text(strip=True) if hours else '?'})",
                   "url": link, "id": rid, "date": date,
                   "author": author.get_text(" ", strip=True) if author else None,
                   "developer": False, "text": clean_text(body, "blockquote") if body else ""}
        nxt = s.select_one("input[name=userreviewscursor]")
        if not cards or not nxt or nxt.get("value") == cursor:
            st["complete"] = True
            break
        if complete and new == 0:
            break
        cursor = nxt["value"]
        offset = int(s.select_one("input[name=userreviewsoffset]")["value"])
        page = int(s.select_one("input[name=p]")["value"])
        if page % 20 == 0:
            log(f"  reviews page {page} ({f.requests} requests)")
    st["ids"] = sorted(seen_before | set(ids))
    state.save()


# ---------------------------------------------------------------- GOG forum

def gog_valid(t):
    return "big_post_main" in t or "topic_s" in t


def gog_last_page(s, prefix):
    n = 1
    for a in s.select("a[href]"):
        m = re.fullmatch(re.escape(prefix) + r"/page(\d+)", a["href"])
        if m:
            n = max(n, int(m.group(1)))
    return n


def gog_date(text):
    m = re.search(r"Posted\s+(.+)$", text.strip())
    if not m:
        return None
    raw = m.group(1).strip()
    for fmt in ("%B %d, %Y", "%b %d, %Y"):
        try:
            return datetime.strptime(raw, fmt).strftime("%Y-%m-%d")
        except ValueError:
            pass
    return raw  # relative dates ("2 days ago") kept as given


def run_gog(f, state):
    board_path = urllib.parse.urlsplit(GOG_BOARD).path
    topics, page, pages = [], 1, 1
    while page <= pages:
        text = f.get(f"{GOG_BOARD}/page{page}", gog_valid, refresh=True)
        if not text:
            break
        s = soup(text)
        pages = max(pages, gog_last_page(s, board_path))
        for row in s.select(".topic_s"):
            a = row.select_one("a.topic_s_a")
            parent = row.parent
            rep = parent.select_one(".replies") if parent else None
            for sp in a.select("span"):
                sp.decompose()
            topics.append({"url": "https://www.gog.com" + a["href"],
                           "title": a.get_text(" ", strip=True),
                           "replies": int(re.sub(r"\D", "", rep.get_text()) or 0) if rep else 0})
        page += 1
    log(f"GOG: {len(topics)} topics")
    for t in topics:
        known = state.get(t["url"])
        changed = known is not None and known.get("replies") != t["replies"]
        path = urllib.parse.urlsplit(t["url"]).path
        first = f.get(t["url"] + "/page1", gog_valid, refresh=changed)
        if not first:
            continue
        pages = gog_last_page(soup(first), path)
        old = known.get("pages", 1) if known else 1
        state[t["url"]] = {"replies": t["replies"], "pages": pages}
        for p in range(1, pages + 1):
            text = first if p == 1 else f.get(f"{t['url']}/page{p}", gog_valid,
                                              refresh=changed and p >= old)
            if not text:
                continue
            for post in soup(text).select(".big_post_main"):
                name = post.select_one(".b_u_name")
                date = post.select_one(".post_date")
                body = post.select_one(".post_text_c") or post.select_one(".post_text")
                nr = post.select_one(".post_nr")
                perm = post.select_one("a.post_perm_link")
                pid = nr.get_text(strip=True) if nr else ""
                yield {"source": "gog", "thread": t["url"], "thread_title": t["title"],
                       "url": ("https://www.gog.com" + perm["href"]) if perm and perm.get("href", "").startswith("/")
                       else f"{t['url']}/page{p}#{pid}",
                       "id": pid,
                       "date": gog_date(date.get_text(" ", strip=True)) if date else None,
                       "author": name.get_text(" ", strip=True) if name else None,
                       "developer": False,
                       "text": clean_text(body, ".quot, .quot_text, blockquote") if body else ""}
    state.save()


# ---------------------------------------------------------------- RPG Codex via Wayback
# rpgcodex.net itself answers with a browser challenge, so its Grimoire threads are
# read from Wayback Machine captures (partial: only pages that were archived).
# Threads are listed under both URL forms the forum has used.  Only captures made
# on or after the cutoff date can hold posts from after it; in each thread the
# first page holding such posts is found by bisection over the captured pages, and
# only that page and later ones are read.

CODEX_CDX = ("https://web.archive.org/cdx/search/cdx?url=rpgcodex.net/forums/{form}grimoire"
             "&matchType=prefix&fl=original,statuscode,timestamp&filter=statuscode:200"
             "&from={since}&limit=50000")
CODEX_FORMS = ("threads/", "index.php?threads/")
# The listing the first fetch runs used (kept so their cached pages are found again).
CODEX_CDX_FIRST = ("https://web.archive.org/cdx/search/cdx?url=rpgcodex.net/forums/threads/grimoire"
                   "&matchType=prefix&fl=original,statuscode,timestamp&filter=statuscode:200"
                   "&limit=20000")


def codex_date(post):
    t = post.select_one("[data-time]")
    if t:
        return iso(t["data-time"])
    t = post.select_one("time[datetime]")
    if t:
        return t["datetime"][:19] + "Z"
    t = post.select_one(".DateTime[title]") or post.select_one(".DateTime")
    raw = (t.get("title") or t.get_text(" ", strip=True)) if t else ""
    for fmt in ("%b %d, %Y at %I:%M %p", "%b %d, %Y"):
        try:
            return datetime.strptime(raw, fmt).strftime("%Y-%m-%dT%H:%M:00")
        except ValueError:
            pass
    return None


def codex_page(f, tid, ts, url):
    """Posts of one archived page (list of dicts), or None if it could not be read."""
    text = f.get(f"https://web.archive.org/web/{ts}id_/{url}",
                 lambda t: "rpgcodex" in t.lower() and "message" in t)
    if not text:
        return None
    s = soup(text)
    title = s.select_one(".titleBar h1, h1.p-title-value")
    title = title.get_text(" ", strip=True) if title else ""
    posts = []
    for post in s.select("li.message[data-author], article.message[data-author]"):
        pid = re.sub(r"\D", "", post.get("id") or post.get("data-content") or "")
        body = post.select_one(".messageText, .bbWrapper")
        if not pid or not body:
            continue
        posts.append({"source": "rpgcodex", "thread": f"https://rpgcodex.net/forums/threads/{tid}/",
                      "thread_title": title, "url": f"https://rpgcodex.net/forums/posts/{pid}/",
                      "archived": f"https://web.archive.org/web/{ts}/{url}",
                      "id": pid, "date": codex_date(post), "author": post["data-author"],
                      "developer": False, "text": clean_text(body, "blockquote, .bbCodeQuote")})
    return posts


def newest(posts):
    return max((p["date"] or "" for p in posts), default="")


def run_codex(f, state, since):
    best = {}   # (thread id, page) -> (timestamp, url)
    listings = [CODEX_CDX.format(form=urllib.parse.quote(form, safe="/"),
                                 since=since.replace("-", "")) for form in CODEX_FORMS]
    listings.append(CODEX_CDX_FIRST)
    for listing in listings:
        cdx = f.get(listing, lambda t: t[:1] != "<", refresh=True)
        for line in (cdx or "").splitlines():
            parts = line.split()
            if len(parts) != 3:
                continue
            url, _, ts = parts
            if ts[:8] < since.replace("-", ""):
                continue
            m = re.search(r"threads/[^/]*?\.(\d+)/(?:page-(\d+))?/?$", url)
            if not m:
                continue
            key = (m.group(1), int(m.group(2) or 1))
            if key not in best or ts > best[key][0]:
                best[key] = (ts, url)
    threads = {}
    for (tid, page), cap in best.items():
        threads.setdefault(tid, []).append((page, cap))
    log(f"Codex (Wayback): {len(threads)} threads, {len(best)} archived pages since {since}")
    # Smallest threads first: the main thread runs to thousands of pages and would hold up the rest.
    for tid in sorted(threads, key=lambda t: (len(threads[t]), int(t))):
        pages = sorted(threads[tid])
        cache = {}

        def read(i):
            if i not in cache:
                page, (ts, url) = pages[i]
                cache[i] = codex_page(f, tid, ts, url)
            return cache[i]

        # Bisect for the first captured page whose newest post is on/after `since`.
        lo, hi = 0, len(pages)
        first = read(0)
        if first is not None and newest(first) < since:
            lo = 1
            while lo < hi:
                mid = (lo + hi) // 2
                posts = read(mid)
                if posts is None or newest(posts) >= since:
                    hi = mid
                else:
                    lo = mid + 1
        if lo:
            log(f"  thread {tid}: skipping {lo} pre-cutoff pages of {len(pages)}")
        for i in range(lo, len(pages)):
            for p in read(i) or []:
                yield p

# ---------------------------------------------------------------- main

class State(dict):
    """Per-source resume state (one file per source, so parallel runs of
    different sources never overwrite each other's state)."""

    def __init__(self, name):
        super().__init__()
        self.file = CACHE / f"state-{name}.json"
        if self.file.exists():
            self.update(json.loads(self.file.read_text()))

    def save(self):
        self.file.parent.mkdir(parents=True, exist_ok=True)
        tmp = self.file.with_suffix(".tmp")
        tmp.write_text(json.dumps(self, indent=0, sort_keys=True))
        tmp.replace(self.file)


RUNNER_OF = {"steam": "steam", "steam-announcements": "steam",
             "steam-reviews": "reviews", "gog": "gog", "rpgcodex": "codex"}


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("sources", nargs="*", default=["steam", "reviews", "gog", "codex"],
                    help="steam, reviews, gog, codex (default: all)")
    ap.add_argument("--offline", action="store_true",
                    help="no network: rebuild the output from the cache only")
    ap.add_argument("--limit", type=int, help="threads per subforum (testing)")
    ap.add_argument("--out", type=Path, default=OUT, help="output file (default: %(default)s)")
    ap.add_argument("--since", default=SINCE,
                    help="drop posts dated before this day (default: %(default)s, the Steam release)")
    args = ap.parse_args()
    out_path = args.out

    f = Fetcher(offline=args.offline)
    posts = {}
    # Keep posts from sources not run this time (they are rebuilt from the cache).
    if out_path.exists():
        for line in out_path.read_text(encoding="utf-8").splitlines():
            p = json.loads(line)
            if RUNNER_OF.get(p["source"]) not in args.sources:
                posts[(p["source"], p["thread"], p["id"])] = p
    runners = {"steam": lambda: run_steam(f, State("steam"), args.limit),
               "reviews": lambda: run_reviews(f, State("reviews")),
               "gog": lambda: run_gog(f, State("gog")),
               "codex": lambda: run_codex(f, State("codex"), args.since)}
    for name in args.sources:
        n0 = len(posts)
        for p in runners[name]():
            posts[(p["source"], p["thread"], p["id"])] = p
        log(f"{name}: {len(posts) - n0} posts")
    dropped = {}
    for key, p in list(posts.items()):
        d = p.get("date") or ""
        if re.match(r"\d{4}-\d\d-\d\d", d) and d[:10] < args.since:
            dropped[p["source"]] = dropped.get(p["source"], 0) + 1
            del posts[key]
    if dropped:
        log(f"dropped posts dated before {args.since}: {dropped}")
    out_path.parent.mkdir(parents=True, exist_ok=True)
    rows = sorted(posts.values(), key=lambda p: (p["source"], p["thread"], p["date"] or "", p["id"]))
    with out_path.open("w", encoding="utf-8") as out:
        for p in rows:
            out.write(json.dumps(p, ensure_ascii=False) + "\n")
    log(f"wrote {len(rows)} posts to {out_path}; {f.requests} requests, "
        f"{len(f.failures)} failures")
    for url, st in f.failures:
        log(f"  failed: {st} {url}")


if __name__ == "__main__":
    main()
