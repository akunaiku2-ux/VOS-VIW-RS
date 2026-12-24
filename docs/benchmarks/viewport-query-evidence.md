# Viewport-query benchmark evidence (PR #3)

## Scope and status

The ignored `viewport_query_matrix` test exercises four bounds (`full`, `outside`,
`quadrant`, `vertical_strip`) at three LOD levels on a synthetic 50,000-node/200,000-edge
fixture. Each case has one warm-up and three measured samples. The workflow's raw-log gate
requires **36 samples and 12 summary cases**.

Two dispatches ran on head `b23cb4b`:

- run `51631880946` (scale check `159592941403`)
- run `51632524346` (scale check `159595090176`)

Both CI gates passed and reported `36 samples, 12 cases`; correctness passed and
`deterministic=true` for every retrieved summary. This is observational evidence, not an
SLO or a complete cross-runner variance claim.

## Annotation limitation

GitHub Actions retains at most 10 notice annotations per step. Each scale check returned
27 annotations, including only 10 viewport-query summary notices. The missing two cases are
`outside` LOD 1 and LOD 2; their absence from the retrieved annotation set is **not** a test
failure. The raw-log gate is the authority for completeness.

The workflow now records the 12 summaries in two steps (six notices each) so all summaries
are retained as annotations. Fresh verification dispatch `51635343606` on head `cafaedc`
passed the raw-log gate and check run `159604537527` returned **12 unique
viewport-query summary notices**, covering all four bounds at all three LOD levels. The
newest-first annotation order matches part 2 followed by part 1 (six notices each). The raw
log remains the completeness source.

## Retrieved comparison (10 cases visible in both old runs)

Times are seconds. `ratio` is the larger run mean divided by the smaller run mean;
`min–max` spans the six measured samples from both runs. The two `outside` LOD 1/2 cases
cannot be included because their notices were truncated.

| Case / LOD | Visible nodes / edges | Run A mean | Run B mean | Ratio | Overall min–max |
|---|---:|---:|---:|---:|---:|
| full/0 | 50000 / 200000 | 0.253172832 | 0.188637914 | 1.342110 | 0.187697717–0.254322374 |
| full/1 | 25000 / 50000 | 0.234427362 | 0.172448039 | 1.359409 | 0.171982244–0.236902991 |
| full/2 | 12500 / 12500 | 0.229324960 | 0.167780384 | 1.366816 | 0.165902164–0.233449880 |
| outside/0 | 0 / 0 | 0.217851122 | 0.159926615 | 1.362194 | 0.158633434–0.219590171 |
| quadrant/0 | 12500 / 41728 | 0.225897837 | 0.165838156 | 1.362158 | 0.165312754–0.226990770 |
| quadrant/1 | 6250 / 9788 | 0.228636974 | 0.162818595 | 1.404244 | 0.162436695–0.241093608 |
| quadrant/2 | 3125 / 2134 | 0.220421530 | 0.162779840 | 1.354108 | 0.162716971–0.222607247 |
| vertical_strip/0 | 10000 / 28400 | 0.223862171 | 0.165555830 | 1.352185 | 0.164549351–0.225919961 |
| vertical_strip/1 | 5000 / 6200 | 0.221401554 | 0.163223668 | 1.356430 | 0.162676902–0.223530980 |
| vertical_strip/2 | 2500 / 1100 | 0.219013902 | 0.162637539 | 1.346638 | 0.161402106–0.219637910 |

The retrieved ratio range is **1.342110–1.404244**. Build times were `0.246019028 s` (A)
and `0.166571270 s` (B). These differences may reflect runner/run variation; they do not
establish a performance regression or an SLO.

## Other verified evidence from the same runs

Node-filter means (run A / run B, seconds): full `0.001963888` / `0.001165264`;
quadrant `0.001176578` / `0.000748846`; center `0.001241395` / `0.000774056`;
vertical_strip `0.001124816` / `0.000736833`; outside `0.000927520` / `0.000611088`.
Ring 50k Louvain elapsed: `6.695156809` / `5.009091836` s.

Earlier Louvain matrix runs `51625827104` and `51626056955` on `c51dcba` passed 18
samples/6 datasets, with cross-run mean ratios `1.306233–1.417997`. Cancellation matrix
run `51629036032` passed 9 samples/3 cases. These are separate fixtures and should not be
combined into a single viewport-performance claim.

## Remaining limits

- The two older runs cannot supply a complete 12-case annotation comparison.
- No local ignored-matrix run is claimed; evidence comes from CI.
- Large-scale real fixtures, memory/CPU/allocation, and UI buffer consumption remain
  outside this evidence.
- The fresh dispatch verifies annotation retention and raw-log completeness only; it does
  not establish an SLO, a complete cross-runner variance claim, or UI buffer consumption.
