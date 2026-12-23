# statforge

Generate GitHub profile stats cards locally with one portable Rust binary.

`statforge` is a local and CI static SVG generator for GitHub README authors. It reads public data from the GitHub REST API and writes offline-renderable stats, top-languages, repository, and gist cards. It does not operate a hosted endpoint, account authorization service, database, or background daemon.

## Install

From a source checkout:

```bash
cargo install --locked --path .
```

Release archives contain exactly one executable (`statforge` or `statforge.exe`). No Rust toolchain, Cargo, config files, fonts, or other runtime resources are required. Release assets use the names `statforge-<version>-<target>.zip` or `.tar.gz`, with `SHA256SUMS` published alongside them.

## Demo

```bash
statforge stats octocat -o stats.svg
statforge languages octocat -o languages.svg
statforge repo octocat/Hello-World -o repo.svg
statforge gist octocat -o gist.svg
```

Embed generated cards in a README:

```markdown
![GitHub stats](stats.svg)
![Top languages](languages.svg)
```

Cards are 450 px wide. Stats and languages are 195 px high, repo is 120 px high, and gist is `80 + 52*N` px high for `N` displayed gists. Every card is a self-contained SVG with no external assets.

## Comparison with hosted card services

| | statforge | Hosted card service |
| --- | --- | --- |
| Runs on | Your machine or GitHub Actions runner | Operator-managed server |
| Deployment | One portable binary | Requires hosted backend |
| Data source | Public GitHub REST API | Usually service-side |
| Authentication | Optional token read from an environment variable | Service OAuth/account flow |
| Storage | No persistent cache or database | Operator-dependent |
| Output | Local SVG file | Remote image URL |
| Legacy URL parameters | Available through `--query` | URL query string |

`statforge` provides no hosted endpoints, browser extension, OAuth application, database, or server-side storage. It does not request private repository data, scrape GitHub web pages, or write to GitHub.

## Commands

```text
statforge stats <USER> -o <SVG> [OPTIONS]
statforge languages <USER> -o <SVG> [OPTIONS]
statforge repo <OWNER/REPO> -o <SVG> [OPTIONS]
statforge gist <USER> -o <SVG> [OPTIONS]
statforge --help
statforge --version
```

`--` ends option parsing. Options are not abbreviated. `statforge` does not read stdin or fetch arbitrary URLs.

## Options

| Option | Default / range | Behavior |
| --- | --- | --- |
| `-o, --output <SVG>` | Required | Output path; must end in `.svg` case-insensitively and cannot be `-`. Existing files are replaced only with `--force`, using atomic replacement. |
| `--token-env <NAME>` | `GITHUB_TOKEN` | Environment variable containing the optional token. Name must match `[A-Z][A-Z0-9_]{0,63}`. A literal token argument is not accepted. |
| `--query <QUERY>` | None | Repeatable legacy URL query string (`key=value&...`). Supported keys are listed below. |
| `--theme <NAME>` | `default` | Built-in theme name, ASCII case-insensitive. |
| `--title <TEXT>` | Card-specific | 0–120 Unicode scalar values. Control characters are rejected. |
| `--hide <LIST>` | Empty | Comma-separated stats keys or language names. Hidden fields are omitted from the SVG. |
| `--hide-rank` | Off | Stats card only; hides ranking. |
| `--layout <KIND>` | `default` | Stats card layout: `default` or `compact`. |
| `--count <N>` | 5 | Ignored on stats. Languages and gist use 1–10, default 5. |
| `--exclude-fork` / `--no-exclude-fork` | Languages skip forks | Languages card skips fork repositories by default. `--no-exclude-fork` includes them. Stats totals are unaffected. |
| `--locale <TAG>` | `en` | Visible labels only: `en`, `zh-CN`, or `ja`. Does not alter data or sorting. |
| `--bg <COLOR>` | Theme value | `transparent` or `#RRGGBB`. |
| `--border <COLOR>` | Theme value | `#RRGGBB`. |
| `--title-color <COLOR>` | Theme value | `#RRGGBB`. |
| `--text-color <COLOR>` | Theme value | `#RRGGBB`. |
| `--icon-color <COLOR>` | Theme value | `#RRGGBB`. |
| `--force` | Off | Allows atomic replacement of an existing regular file. Directories, links, and special files are rejected. |
| `--timeout <SECONDS>` | 20 | ASCII decimal integer in 1–120. |
| `-h, --help` | — | Shows all options, defaults, exit codes, and examples for the command. |
| `-V, --version` | — | Root command prints `statforge 0.1.0` and exits. |

Unknown options, repeated switches, missing values, invalid colors, out-of-range values, and options used on the wrong card type exit with code 2.

## Card fields

- **Stats:** public repository count, followers, following, total stars, total forks, contribution years, and login. Avatars are not displayed. Contribution totals are not fabricated; the card shows `Public activity unavailable`.
- **Languages:** top N languages by GitHub language bytes, with percentage and optional progress bar. Zero language data displays `No language data`.
- **Repo:** `owner/repo`, description, language, stars, forks, and open issues.
- **Gist:** up to N public gists ordered by update time descending, then gist ID ascending. Shows gist name, description, and language when provided. Gist stars and forks are not displayed.

Hiding a language removes it from the displayed list; remaining percentages are not renormalized.

## Legacy query compatibility

`--query` parses legacy URL parameters locally. Parameter names are case-sensitive. Booleans accept only lowercase `true`/`false`. Integers accept ASCII digits only. Percent decoding is strict, and `+` decodes to a space. Duplicate keys and unknown keys are `ERROR ARGS`. Explicit CLI options override query values.

| Query key | Card types | Behavior |
| --- | --- | --- |
| `username` | All | Must match the positional GitHub login; otherwise `ERROR ARGS`. |
| `show_icons` | stats, repo | `true` shows icons; default `false`. |
| `hide` | stats, languages | Equivalent to `--hide`. |
| `hide_title` | All | `true` hides the title. |
| `hide_rank` | stats | Equivalent to `--hide-rank`. |
| `rank_icon` | stats | `default`, `github`, `github_dark`, or `percentile`; default `default`. |
| `line_height` | stats, languages | Integer 20–40 px; default 25. |
| `title_color` | All | Equivalent to `--title-color`. |
| `text_color` | All | Equivalent to `--text-color`. |
| `icon_color` | stats, repo | Equivalent to `--icon-color`. |
| `bg_color` | All | `transparent` or `#RRGGBB`; equivalent to `--bg`. |
| `border_color` | All | Equivalent to `--border`. |
| `theme` | All | Built-in theme name from the list below. |
| `custom_title` | All | Equivalent to `--title`. |
| `count_private` | stats | Only `false` is accepted. `true` is rejected because only public data is supported. |
| `include_all_commits` | stats | Accepted, but no commit count is produced; emits `WARN UNSUPPORTED_METRIC`. |
| `locale` | All | Equivalent to `--locale`. |
| `langs_count` | languages | Equivalent to `--count`; 1–10. |
| `hide_progress` | languages | `true` hides the progress bar. |
| `size_weight` | languages | Rejected; language ordering uses GitHub byte counts. |
| `exclude_repo` | stats, languages | Comma-separated repository names. Matches `owner/name` or a same-owner repository name case-insensitively. Excludes matching repositories from displayed aggregates; API pagination still fetches them. |
| `show_owner` | repo | `true` displays the repository owner. |
| `description_lines_count` | repo, gist | Integer 1–5, default 2. Clips by SVG character lines. |
| `show` | stats | Comma list. Allowed entries: `reviews`, `discussions`, `prs_merged`, `prs_merged_percentage`, `issues`, `contribs`. Unsupported metrics emit `WARN UNSUPPORTED_METRIC` and are ignored. |

The legacy parameters `card_width`, `card_height`, `border_radius`, `cache_seconds`, `api_domain`, `exclude`, and `custom_image` are not supported and are rejected.

## Themes

Built-in theme names:

```text
default, default_repocard, transparent, radical, merko, gruvbox, tokyonight, onedark,
cobalt, synthwave, highcontrast, dracula, prussian, monokai, vue, vue-dark,
shades-of-purple, nightowl, buefy, blue-green, algolia, great-gatsby, darcula, bear,
solarized-dark, solarized-light, chartreuse-dark, nord, gotham, material-palenight,
graywhite, vision-friendly-dark, ayu-mirage, midnight-purple, calm, flag-india, omni,
react, jolly, maroongold, yeblu, blueberry, slateorange, kacho_ga, outrun, ocean_dark,
city_lights, github_dark, discord_old_blurple, aura_dark, panda, noctis_minimus, swift,
aura, apprentice, moltack, codeSTACKr, rose, catppuccin_mocha, date_night, one_dark_pro,
rose_pine, holi
```

Explicit color options override theme values. `transparent` or `--bg transparent` produces a card without a background fill.

## API, limits, and privacy

- Requests use `https://api.github.com` REST API v3 over HTTPS with TLS certificate validation enabled.
- Required headers include `Accept: application/vnd.github+json`, `X-GitHub-Api-Version: 2022-11-28`, and `User-Agent: statforge/0.1.0`.
- Set a token through `GITHUB_TOKEN` (or the variable named by `--token-env`). If the variable is missing or empty, requests are anonymous. Tokens are never accepted as command-line values and are never written to stdout, stderr, error messages, URLs, filenames, logs, or generated SVG.
- Only public data is requested. Private repositories, private contributions, GraphQL, web scraping, and write operations are not used.
- Stats requests read the user profile, public repositories with complete pagination, followers/following counts, and total repository stars/forks. Contribution year labels show the current UTC year and the previous three years; contribution totals are shown as `Public activity unavailable` rather than inferred.
- Languages requests use each repository's `/languages` endpoint and aggregate byte counts. Sorting is descending by bytes, then ascending by language UTF-8 bytes.
- Gists use `/users/{user}/gists?per_page=100` and are sorted by update time descending, then gist ID ascending.
- Pagination is limited to 10 pages of 100 items per request. If a next page remains after the limit, the command emits `WARN TRUNCATED` and exits 0.
- Requests retry at most 3 attempts for connection timeouts and HTTP 502/503/504, with 250 ms and 500 ms backoff, honoring `Retry-After` within the configured timeout. The default timeout is 20 seconds.
- Anonymous rate-limit headers are checked. If GitHub reports `X-RateLimit-Remaining: 0`, the command reports the reset time when available and exits 4.
- No telemetry, analytics, cross-run cache, or persistent data store is used.

## Proxy configuration

`statforge` reads proxy settings from environment variables only. There is no `--proxy` option.

For the fixed HTTPS target `api.github.com`, routing is selected as follows:

1. **Bypass list.** The first non-empty value among `NO_PROXY` and `no_proxy` is used. It is comma-separated; surrounding whitespace and empty entries are ignored, and host names are matched ASCII case-insensitively. For `api.github.com`, entries `*`, `api.github.com`, `github.com`, and `.github.com` bypass the proxy. Entries such as `hub.com`, `localhost`, or the proxy hostname do not match `api.github.com`. When bypassed, the connection is direct and unused proxy variables are not validated.
2. **Proxy selection.** When not bypassed, the first non-empty value, after trimming surrounding whitespace, is selected in this order: `HTTPS_PROXY`, `https_proxy`, `HTTP_PROXY`, `http_proxy`. Empty values are treated as unset. If all four are empty, the connection is direct. `ALL_PROXY`, `all_proxy`, OS proxy settings, and configuration files are not used.

The same policy applies to every GitHub API request for all four card types, including pagination, concurrent requests, and retries. After selecting a proxy, `statforge` does not fall back to a lower-priority variable, a system proxy, or a direct connection.

Accepted proxy values are absolute `http://` or `https://` URLs containing a host and an optional port. All API traffic uses HTTPS, so the client establishes an HTTP CONNECT tunnel through the selected proxy to `api.github.com:443`. This HTTP CONNECT behavior applies equally when the selected variable is `HTTP_PROXY` or `http_proxy`. The proxy must permit CONNECT to the API host. An invalid or unsupported selected value fails before any request is sent, exits with code 5, and reports:

```text
ERROR NETWORK Invalid <VAR> proxy URL. Use an HTTP or HTTPS proxy URL.
```

`<VAR>` is the selected environment variable name. Diagnostics never echo the proxy URL, proxy username or password, token, authorization headers, or response body. If the proxy requires authentication, supply credentials in the selected proxy URL according to your proxy operator's usual URL format.

### One-command proxy examples

Linux or macOS shell, for one invocation:

```bash
HTTPS_PROXY=http://proxy.example:8080 statforge stats octocat -o stats.svg
```

Bypass the proxy for the API host during one invocation:

```bash
HTTPS_PROXY=http://proxy.example:8080 NO_PROXY=api.github.com \
  statforge languages octocat -o languages.svg
```

Windows PowerShell session example:

```powershell
$env:HTTPS_PROXY = "http://proxy.example:8080"; statforge stats octocat -o stats.svg
```

`proxy.example` is a reserved example hostname. Replace it with the HTTP CONNECT proxy for your environment. When debugging, confirm which supported variable is selected and whether `NO_PROXY`/`no_proxy` bypassed it; do not print the full environment because it may contain secrets.

### Common proxy errors

- `Cannot reach proxy configured by <VAR>`: the selected proxy could not be reached or failed before a GitHub response. Check the proxy host, port, and running service. Lower-priority variables and direct access are not tried as fallbacks.
- `Cannot reach api.github.com directly`: the direct route failed during name resolution, connection, routing, or handshake. Check DNS and outbound HTTPS access, or set a supported proxy variable. If the direct route was chosen by bypass, check `NO_PROXY` and `no_proxy`.
- `Cannot reach api.github.com over verified TLS`: check the trusted CA bundle and any HTTPS inspection proxy. TLS certificate and hostname verification remain enabled.
- `Timed out reaching <endpoint> within the <N>s request budget`: check proxy or target latency, or increase `--timeout` within 1–120 seconds. The timeout is a single total request budget.
- If a proxy rejects CONNECT or requires authentication, check its permissions and credentials. These are proxy `NETWORK` failures, not GitHub `AUTH` or `API_FORBIDDEN` responses.
- An invalid selected proxy URL is fatal. Fix or unset that selected variable; another proxy variable is not used instead.

## Output and exit codes

Successful runs print one line to stdout:

```text
Generated <path>
```

Warnings go to stderr. Failures print a single-line `ERROR <CODE> <English remedy>` first and do not print stack traces, tokens, or API response bodies.

| Exit code | Error codes | Meaning |
| --- | --- | --- |
| 0 | — | Card generated successfully, including truncated pagination cases with warnings. |
| 1 | `ERROR IO`, `ERROR SVG` | Local file IO or SVG serialization/validation failure. |
| 2 | `ERROR ARGS` | Invalid command or arguments, with a short remedy and help hint. |
| 3 | `ERROR NOT_FOUND` | User or repository not found. |
| 4 | `ERROR RATE_LIMIT` | GitHub rate limit or quota exhausted; reset time is included when available. |
| 5 | `ERROR NETWORK`, `ERROR AUTH`, `ERROR API_FORBIDDEN`, `ERROR API_ERROR`, `ERROR API_RESPONSE` | Network/TLS failure, authentication failure, permission failure, GitHub API status error, or invalid API response. |

## Offline SVG

Generated files are SVG 1.1 XML documents with UTF-8 encoding, no BOM, LF line endings, an XML declaration, and an `svg` root with `xmlns`, `width`, `height`, and `viewBox`. They contain only inline SVG elements and CSS attributes. There are no scripts, `<image>` elements, external fonts, `@import` rules, `foreignObject`, data URLs, remote references, or network requests when opened offline.

API text is XML-escaped, control characters are removed, and truncation respects Unicode character boundaries. Hidden fields do not appear in the SVG. For the same API responses and options, output is byte-identical. Files are written to a same-directory temporary file, validated, and published with an atomic replacement; failures do not leave a target or temporary file behind.

## GitHub Actions

Copy `.github/workflows/update-cards.yml` into the repository containing your profile README. It:

- runs daily at 06:00 UTC and on manual `workflow_dispatch`;
- downloads the release executable for the runner;
- generates at least `stats.svg` and `languages.svg`;
- checks `git diff` and commits only when card output changes;
- receives the token only through the `GITHUB_TOKEN` environment variable;
- uses `contents: write` permission for committing generated cards.

Enable repository Actions and ensure workflow permissions allow content writes if your repository policy requires explicit approval. This workflow runs in your repository; `statforge` does not operate a service on your behalf.

## Development

Requires Rust 1.85.1 and the locked dependency set.

```bash
cargo fmt --all -- --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

Tagging `v*.*.*` triggers `.github/workflows/release.yml`, which runs formatting, tests, clippy, release builds, version checks, and fixture SVG smoke checks on Windows x64 MSVC, macOS arm64, and Linux x64 GNU, then publishes the three archives plus `SHA256SUMS`.
