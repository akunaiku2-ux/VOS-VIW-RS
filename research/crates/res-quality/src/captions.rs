//! X-05 — deterministic auto-captions, alt-text and methods snippets
//! (EN & ID, template-based, no LLM).

use crate::Lang;

/// PRISMA flow counts for captions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrismaCounts {
    pub initial: usize,
    pub duplicates_removed: usize,
    pub screened: usize,
    pub included_final: usize,
}

fn fmt_num(n: usize, lang: Lang) -> String {
    let digits = n.to_string();
    let sep = match lang {
        Lang::En => ',',
        Lang::Id => '.',
    };
    let bytes = digits.as_bytes();
    let mut out = String::new();
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(sep);
        }
        out.push(*b as char);
    }
    out
}

/// PRISMA 2020 flow caption (Figure/Gambar numbering supplied by caller).
pub fn prisma_caption(figure_label: &str, counts: &PrismaCounts, lang: Lang) -> String {
    match lang {
        Lang::En => format!(
            "{}. PRISMA 2020 flow diagram for study selection (initial n = {}; duplicates removed = {}; screened = {}; included = {}).",
            figure_label,
            fmt_num(counts.initial, lang),
            fmt_num(counts.duplicates_removed, lang),
            fmt_num(counts.screened, lang),
            fmt_num(counts.included_final, lang)
        ),
        Lang::Id => format!(
            "{}. Diagram alir PRISMA 2020 untuk proses seleksi studi (n awal = {}; duplikat dihapus = {}; disaring = {}; disertakan akhir = {}).",
            figure_label,
            fmt_num(counts.initial, lang),
            fmt_num(counts.duplicates_removed, lang),
            fmt_num(counts.screened, lang),
            fmt_num(counts.included_final, lang)
        ),
    }
}

/// Parameters rendered into the methods snippet.
#[derive(Debug, Clone, PartialEq)]
pub struct MethodsParams {
    pub app_name: String,
    pub app_version: String,
    pub seed: u64,
    pub counting: String,
    pub normalization: String,
    pub clustering: String,
    pub resolution: f64,
    pub modularity_q: f64,
    pub retrieval_date: String,
}

/// Deterministic methods snippet (EN/ID) from actual run parameters.
pub fn methods_snippet(p: &MethodsParams, lang: Lang) -> String {
    match lang {
        Lang::En => format!(
            "Mapping was produced with {} v{} (seed = {}, counting = {}, normalisation = {}, clustering = {} res = {:.2}, Modularity Q = {:.3}) on a corpus retrieved on {}.",
            p.app_name,
            p.app_version,
            p.seed,
            p.counting,
            p.normalization,
            p.clustering,
            p.resolution,
            p.modularity_q,
            p.retrieval_date
        ),
        Lang::Id => format!(
            "Pemetaan dibuat menggunakan {} v{} (seed = {}, counting = {}, normalisasi = {}, klaster = {} res = {:.2}, Modularity Q = {:.3}) pada korpus yang ditarik tanggal {}.",
            p.app_name,
            p.app_version,
            p.seed,
            p.counting,
            p.normalization,
            p.clustering,
            p.resolution,
            p.modularity_q,
            p.retrieval_date
        ),
    }
}

/// Alt-text for a chart from its kind + mapped columns (EN).
pub fn chart_alt_text(
    kind: &str,
    x_title: Option<&str>,
    y_title: Option<&str>,
    lang: Lang,
) -> String {
    fn field<'a>(v: Option<&'a str>) -> &'a str {
        v.unwrap_or("value")
    }
    match lang {
        Lang::En => format!(
            "Chart of type {kind}: horizontal axis shows {}, vertical axis shows {}.",
            field(x_title),
            field(y_title)
        ),
        Lang::Id => format!(
            "Grafik jenis {kind}: sumbu horizontal menunjukkan {}, sumbu vertikal menunjukkan {}.",
            field(x_title),
            field(y_title)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prisma_caption_both_languages() {
        let counts = PrismaCounts {
            initial: 1248,
            duplicates_removed: 312,
            screened: 936,
            included_final: 28,
        };
        let en = prisma_caption("Figure 1", &counts, Lang::En);
        assert!(en.contains("1,248") && en.contains("included = 28"), "{en}");
        let id = prisma_caption("Gambar 1", &counts, Lang::Id);
        assert!(
            id.contains("1.248") && id.contains("disertakan akhir = 28"),
            "{id}"
        );
    }

    #[test]
    fn methods_snippet_includes_params() {
        let p = MethodsParams {
            app_name: "VOSviewer-Research".to_string(),
            app_version: "1.1.0".to_string(),
            seed: 42,
            counting: "fractional".to_string(),
            normalization: "Association Strength".to_string(),
            clustering: "Leiden CPM".to_string(),
            resolution: 1.0,
            modularity_q: 0.614,
            retrieval_date: "2026-12-27".to_string(),
        };
        let en = methods_snippet(&p, Lang::En);
        assert!(en.contains("seed = 42"));
        assert!(en.contains("Q = 0.614"));
        let id = methods_snippet(&p, Lang::Id);
        assert!(id.contains("Pemetaan dibuat menggunakan"));
    }

    #[test]
    fn alt_text_fallbacks() {
        let t = chart_alt_text("scatter", None, Some("citations"), Lang::En);
        assert!(t.contains("citations"));
        let t2 = chart_alt_text("bar", Some("group"), None, Lang::Id);
        assert!(t2.contains("group"));
    }
}
