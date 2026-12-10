# Community post fetcher

`fetch.py` collects public player posts about Grimoire so bug reports and wishes can be triaged.

Sources:

- Steam discussions for app 650670: every subforum listed on the discussions page and the comments under the
  game's announcements, every thread, every comment page.
- Steam user reviews (English), through the community hub's review pages. The store's JSON reviews API
  redirected to the store front when this was written, so the hub pages are used instead.
- The GOG forum board for the game.
- RPG Codex threads about Grimoire, read from Wayback Machine captures (rpgcodex.net itself answers with a
  browser challenge). Threads are listed under both URL forms the forum used; only captures made on or after
  the cutoff are used, and in each thread the first page holding post-cutoff posts is found by bisection, so
  pages with only older posts are not read. Post URLs point at the live forum, `archived` at the capture read.
  Threads are read smallest first (the main thread runs to hundreds of pages). A capture that holds a challenge
  page instead of the thread fails only that page; some late pages of the main thread exist only as such captures.

Cutoff: posts dated before the game's Steam release (2017-08-04) are dropped from the output for every
source (`--since YYYY-MM-DD` changes it). This removes the pre-release and Early Access discussion.

Not fetched: archive.today (CAPTCHA). The old official forum has only a few empty index pages in the Wayback
Machine.

## Usage

```
nice -n 19 ionice -c 3 python3 tools/scrape/fetch.py            # all sources (steam reviews gog codex)
nice -n 19 ionice -c 3 python3 tools/scrape/fetch.py steam gog  # some sources
python3 tools/scrape/fetch.py --offline                          # rebuild output from the cache only
nice -n 19 ionice -c 3 python3 tools/scrape/fetch.py codex      # resume the RPG Codex fetch
```

Needs Python 3 with `beautifulsoup4` and `lxml`.

- Pages are cached under `data/scrape/` (gitignored). Cached pages are not fetched again. Forum index pages
  are always refetched; a thread whose reply count changed has its first and last known pages refetched and
  any new pages fetched, so a rerun picks up new posts. Resume state is in `data/scrape/state-<source>.json`.
- Pace: one request at a time per host, 6 s apart plus a random 0-3 s. A lock file per host
  (`data/scrape/locks/`) stops a second fetch process from using a host that another one is using.
- Stop on throttle: a 429, a 403 or a challenge/CAPTCHA page stops all requests to that host for the rest of
  the run (no retries); rerun later and the cache resumes. On the Wayback Machine an archived challenge page, and anywhere a
  page that comes back 200 but fails validation, is given up at once without counting against the host. 5xx and network errors back off (1, 3, 5 min) and
  the host is given up after 3 failures in a row. Pages that fail validation are never cached. The User-Agent
  is generic.
- Output: `data/posts.jsonl` (gitignored, never committed: it is bulk post text), one JSON object per post, rebuilt on every run:
  `source, thread, thread_title, url, id, date, author, developer, text` (RPG Codex posts also `archived`). Quoted text of other posts is removed
  from `text`. `developer` is true for posts Steam marks as from the developer. A full Steam run from an empty cache is
  about 500 requests (roughly an hour at this pace).

## Reading the output

`show.py` prints posts one per line (`[index] date author*DEV* id: text`), filtered by source, thread,
date or regex; `--titles` lists the threads with their post counts:

```
python3 tools/scrape/show.py data/posts.jsonl --source steam --titles
python3 tools/scrape/show.py data/posts.jsonl --thread "Suggestions" --after 2019-11 --max 300
```

