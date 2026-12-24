# NOTICE-CORE

Biblionexa (core engine, crate `bibsna-*`) dikembangkan secara clean-room
dengan target lisensi **Apache-2.0**. Lihat `LICENSE`.

## Atribusi referensi ilmiah (konsep & paper, bukan penyalinan kode)

- **VOS mapping**: van Eck, N. J., & Waltman, L. (2010). *Software survey:
  VOSviewer, a computer program for bibliometric mapping.* Scientometrics,
  84(2), 523–538. Konsep energi VOS diimplementasikan ulang secara mandiri;
  tidak ada kode VOSviewer yang disalin. Penamaan parameter mengikuti
  dokumentasi konsep yang diaudit (CWTSLeiden/networkanalysis berlisensi MIT
  hanya dibaca sebagai referensi konsep; lihat `docs/core-audit.md`).
- **Association Strength & fractionalization**: van Eck & Waltman (2009),
  *How to normalise cooccurrence data? an analysis of bibliometric networks*,
  Journal of Informetrics, 3(4), 363–378.
- **Leiden**: Traag, V. A., Waltman, L., & van Eck, N. J. (2019). *From Louvain
  to Leiden: guaranteeing well-connected communities.* Scientific Reports, 9.
- **ForceAtlas2**: Jacomy, M., Venturini, T., Heymann, S., & Bastian, M. (2014).
  *Force Atlas2, a continuous graph layout algorithm for handy network
  visualization designed for the Gephi software.* PLoS ONE, 9(6). (Paper CC-BY.)
  Implementasi clean-room; crate `forceatlas2` (AGPL-3.0) **tidak** digunakan.
- **Betweenness**: Brandes, U. (2001). *A faster algorithm for betweenness
  centrality.* Journal of Mathematical Sociology, 25(2–3), 163–177.
- **PageRank**: Page, L., Brin, S., Motwani, R., & Winograd, T. (1999).
  *The PageRank citation ranking: bringing order to the web.*
- **Kleinberg bursts**: Kleinberg, J. (2003). *Bursty and hierarchical structure
  in streams.* Data Mining and Knowledge Discovery, 7, 373–397.
- **Bradford**: Bradford, S. C. (1934). *Sources of information on specific
  subjects.* Engineering, 137, 85–86.
- **Lotka**: Lotka, A. J. (1926). *The frequency distribution of scientific
  productivity.* Journal of the Washington Academy of Sciences, 16, 317–323.
- **Callon thematic map**: Callon, M., Courtial, J.-P., & Laville, F. (1991).
  *Co-word analysis as a tool for describing the network of interactions
  between basic technologies.* Scientometrics, 22(1), 155–179.
- **Structural holes**: Burt, R. S. (1992). *Structural Holes: The Social
  Structure of Competition.* Harvard University Press.
- **Barnes-Hut**: Barnes, J., & Hut, P. (1986). *A hierarchical O(N log N)
  force-calculation algorithm.* Nature, 324, 446–449.
- **Fruchterman-Reingold**: Fruchterman, T. M. J., & Reingold, E. M. (1991).
  *Graph drawing by force-directed placement.* Software: Practice and
  Experience, 21(11), 1129–1164.
- **Karate Club fixture**: Zachary, W. W. (1977). *An information flow model
  for conflict and fission in small groups.* Journal of Anthropological
  Research, 33(4), 452–473. Nilai tepi mengikuti dataset klasik yang sama
  (pernyataan tepi bersifat faktual). Atribusi ini bukan clearance lisensi
  data; status review lisensi/atribusi dicatat di
  `docs/core-audit/license-and-attribution.md`. Audit tersebut tidak
  menyetujui atau mengganti fixture/dataset.

## Dependensi crate (contoh)

Proyek ini mengandalkan crate berlisensi permisif (MIT/Apache-2.0/BSD/ISC/
MPL-2.0/MIT dst.): serde, serde_json, thiserror, rayon, rusqlite
(bundled SQLite), ureq (rustls), uniffi (MPL-2.0). Daftar lengkap hasil audit
ada pada `Cargo.lock` dan laporan `cargo-deny`/`cargo-audit` di CI.
Lisensi GPL/AGPL dan crate AGPL ditolak oleh `rust/deny.toml`.

## Merek dagang

VOSviewer, Gephi, CiteSpace, Bibliometrix, dan UCINET adalah merek/produk
pihak ketiga. Biblionexa adalah proyek independen dan tidak terafiliasi
dengan pemilik merek tersebut; nama-nama itu hanya dipakai secara deskriptif
untuk kompatibilitas format dan perbandingan fungsional.
