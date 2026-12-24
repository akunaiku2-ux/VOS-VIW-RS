# Dataset licence and attribution review (2026-12-24)

## Decision and scope

**No candidate is approved for import or replacement in this review.** The Apache-2.0
project needs an explicit chain of title for every graph, attribute, coordinate, and
processing rule that will be distributed. A repository-level licence, a software
licence, or the words “public domain” are not treated as sufficient evidence by
themselves.

This is a source review, not legal advice. No candidate data has been downloaded into
the repository, no fixture has been replaced, and no project licence has been changed.
The existing Karate fixture in `rust/crates/bibsna-algo/src/community.rs` therefore
remains without a verified distribution licence.

## Review criteria

A candidate needs all of the following recorded before approval:

1. the exact source revision, file, and transformation used;
2. the rights holder and an explicit licence or public-domain dedication covering the
   **data**, including any database rights;
3. attribution, share-alike, notice, or other distribution obligations;
4. clearance of upstream material when the candidate is a derivative; and
5. a small, versioned attribution/provenance notice shipped with any adopted fixture.

CC BY 4.0 requires attribution and may impose downstream conditions. It is not a
public-domain dedication, and it is not automatically a grant from every upstream
rights holder. Whether a particular CC BY dataset can be distributed in this
Apache-2.0 project must be assessed from its actual rights chain and attribution
compliance; this review does not give a legal compatibility opinion. The Apache-2.0
licence of the project does not itself license third-party data.

## Findings

| Candidate | What was found | Assessment / remaining action |
|---|---|---|
| In-repo Zachary Karate fixture | `networkx/generators/social.py` contains a 34-node weighted matrix and cites Zachary (1977), Table 3. NetworkX `LICENSE.txt` is BSD-3-Clause for the software. No CC0/public-domain dedication for the data was verified. | **Not cleared.** NetworkX's software licence does not license the data. Establish rights in the original table/data and the fixture's attribution before distribution. |
| `statnet.data` Zachary data (`data/zach.rda`) | `DESCRIPTION` declares CC BY 4.0 for the R package. The Zachary data page's standard license section says the dataset is CC BY 4.0 unless its Source section specifies otherwise, and requests citation of the original authors and package. Its Source names the UCI/UCINet machine-readable sociomatrix and Zachary (1977); `zach.rda` exists. | **Attribution-required candidate, not cleared.** Reconcile the package/data-page CC BY language with the original UCI/Zachary terms and record the required attribution. Do not infer public-domain status. |
| `jieunbyun/network-datasets` IEEE 14/30/57/118/300 | Each `dataset.yaml` declares `CC-BY-4.0` and cites Byun/Ryu/Straub (2024). IEEE 118 also contains a provenance document tracing the electrical records to IEEE/MATPOWER and the JSON/scripts to Byun et al./TSUM. MATPOWER's `LICENSE` says its BSD license does **not** cover the distributed case files and that they were included with permission or converted from a public source in most cases. The registry lists IEEE 118 as 1.0.0 while its `dataset.yaml` is 1.1.0. | **Metadata is explicit but upstream clearance is incomplete.** Verify the permission/source terms behind the IEEE/MATPOWER case files and the TSUM/rights chain, pin the exact version, and preserve attribution before approval. |
| `jieunbyun/network-datasets` distribution substation (Liang et al. 2022) | `dataset.yaml` declares CC-BY-4.0 and cites Liang et al. Provenance says the schematic was manually digitised from Figure 6(A), with mappings/parameters from Tables 1–2. | **Promising documented CC BY candidate, but not approved.** Confirm that the redistributor has rights in the digitised figure-derived data and prepare the Liang citation/notice. |
| `jieunbyun/network-datasets` Hebei transport (Liu et al. 2021) | `dataset.yaml` declares CC-BY-4.0 and cites Liu et al. Provenance says nodes/arcs were digitised from Figure 7; the optional `nodes_geo.json` georeferencing uses Wikidata city coordinates. | **Not cleared without upstream/rights review.** A downstream CC BY label does not establish the paper's or Wikidata's terms; retain the required source/attribution chain. |
| `jieunbyun/network-datasets` EMA highway | `dataset.yaml` declares CC-BY-4.0 and cites Byun et al. Provenance traces the topology to `bstabler/TransportationNetworks`; the optional `nodes_geo.json` georeferencing uses OpenStreetMap/Nominatim control points. | **Not cleared without upstream terms review.** Reconcile TransportationNetworks, OSM, and the paper/redistributor rights before adoption. |
| `jieunbyun/network-datasets` `toynet_11edges` | Documentation has placeholder provenance fields and the dataset root has no `dataset.yaml`. | **Not usable for clearance.** Supply real provenance, source, and an explicit data licence first. |
| `greenelab/knowledge-graph-review` | README declares repository-wide CC BY 4.0 and CC0 for selected patterns (`*.json`, `*.tsv`, `*.yaml`, etc.). The `master` tree contains manuscript/build material and an SVG figure, but no graph edge-list fixture. GitHub metadata reports `Other`, not a clean SPDX licence. | **No actual graph fixture verified.** Do not treat the licence files alone as a dataset grant; identify and inspect an exact data file and its upstream terms if one is later proposed. |
| `digitilius/poincare` | Root licence is PolyForm Small Business License 1.0.0, with a Required Notice and a small-business threshold. GitHub reports `Other`. | **Not suitable as an unconditional Apache-2.0 data grant.** Permission must be obtained or a genuinely licensed alternative used. |

## Practical conclusion

**No candidate has completed the project's full clearance review.** Some candidates have
explicit CC BY metadata, provenance, and attribution/citation instructions; those are
documented candidates, not approvals. The curated `network-datasets` candidates and the
`statnet.data` Zachary package still need their upstream rights chain and exact notices
reconciled. The existing Karate fixture should not be represented as licensed merely
because it appears in NetworkX or another permissively licensed repository.

Before any adoption, add a versioned `THIRD_PARTY_NOTICES`/provenance record containing
the exact source URL and revision, licence text, copyright/attribution lines, and any
required change notice. Do not add or replace real-graph fixtures until that review is
complete; continue using explicitly generated test graphs for new fixtures. The existing
Karate fixture remains under review rather than being silently replaced or approved.

## Attribution to carry forward if a candidate is later approved

- **statnet.data Zachary:** cite Handcock et al. (2021), *statnet.data: Network
  Datasets for the Statnet Suite*, R package version 0.1-0, <https://statnet.org>,
  together with Zachary (1977), *Journal of Anthropological Research* 33(4),
  452–473, and the UCI/UCINet source named in `zach.Rd`. Retain the CC BY 4.0
  license and indicate any adaptation.
- **IEEE candidates:** use the citation in the exact `dataset.yaml` version and
  the provenance's requested citations. For IEEE 118 these include Byun, Ryu,
  and Straub (2024), arXiv:2410.22363, and Chan, Papaioannou, and Straub (2024),
  *Reliability Engineering & System Safety*, 110009; retain the IEEE CDF/MATPOWER
  source notice and pin the version before distribution.
- **Distribution substation:** cite Liang, Blagojevic, Xie, and Stojadinovic
  (2022), *Earthquake Engineering & Structural Dynamics* 51(11), 2690–2707, and
  retain the figure/table provenance and CC BY 4.0 notice.
- **Hebei and EMA:** retain their dataset-specific paper citations and any
  applicable upstream TransportationNetworks, Wikidata, or OpenStreetMap notices
  for the files actually used, including optional georeferenced files.

These are attribution requirements to evaluate, not evidence that the upstream
rights chain has been cleared.

## Sources inspected

- NetworkX: `networkx/generators/social.py`, `LICENSE.txt` — BSD-3-Clause software licence; Karate citation/matrix.
- statnet.data: `DESCRIPTION`, `LICENSE.md`, `man/zach.Rd`, `R/zach.R`, `man-roxygen/data.R`, `data/zach.rda` — CC BY 4.0 package metadata, dataset-page default licence language, and Zachary files.
- MATPOWER: `LICENSE` and `data/ieee118.m` — BSD code licence expressly excludes case files; IEEE 118 case-file conversion/provenance header.
- jieunbyun/network-datasets: root `LICENSE`, `README.md`, `registry.json`; IEEE 14/30/57/118/300 `dataset.yaml` and provenance; distribution-substation, Hebei, EMA provenance; toynet documentation.
- greenelab/knowledge-graph-review: `README.md`, `LICENSE.md`, `LICENSE-CC0.md`, and the `master` tree (no graph edge-list fixture found).
- digitilius/poincare: root `LICENSE` — PolyForm Small Business License 1.0.0.

This review does not approve, import, replace, or redistribute any candidate dataset.
