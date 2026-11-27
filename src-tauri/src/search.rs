use crate::models::{SearchHit, TaxiLocation};

const STOPWORDS: &[&str] = &[
    "a", "al", "de", "del", "el", "la", "los", "las", "en", "por", "para", "ir", "hacia",
    "hasta", "un", "una", "me", "llevas", "llevame", "voy",
];

/// Strips Spanish diacritics, lowercases ASCII, replaces non-alphanumeric chars with spaces,
/// and collapses repeated whitespace.
pub fn normalize_basic(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = true;

    for ch in input.chars() {
        let mapped = match ch {
            'á' | 'à' | 'ä' | 'â' | 'Á' | 'À' | 'Ä' | 'Â' => Some('a'),
            'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => Some('e'),
            'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => Some('i'),
            'ó' | 'ò' | 'ö' | 'ô' | 'Ó' | 'Ò' | 'Ö' | 'Ô' => Some('o'),
            'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => Some('u'),
            'ñ' | 'Ñ' => Some('n'),
            'ç' | 'Ç' => Some('c'),
            c if c.is_ascii_alphanumeric() => Some(c.to_ascii_lowercase()),
            _ => None,
        };

        match mapped {
            Some(c) => {
                out.push(c);
                prev_space = false;
            }
            None => {
                if !prev_space {
                    out.push(' ');
                    prev_space = true;
                }
            }
        }
    }

    if out.ends_with(' ') {
        out.pop();
    }
    out
}

/// Spanish phonetic normalizer:
/// `qu->k`, `ch->x`, `ll->i`, `y->i`, `v->b`, `z->s`, `ce/ci->se/si`, `c->k`, `ge/gi->je/ji`,
/// `w->u`, strips `h`, collapses consecutive duplicate characters.
pub fn phonetic_es(normalized: &str) -> String {
    let mut result = String::with_capacity(normalized.len());
    let mut scratch = String::with_capacity(32);
    for (idx, word) in normalized.split_whitespace().enumerate() {
        if idx > 0 {
            result.push(' ');
        }
        phonetic_word(word, &mut scratch, &mut result);
    }
    result
}

fn phonetic_word(word: &str, stage1: &mut String, out: &mut String) {
    stage1.clear();
    let bytes = word.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        let b = bytes[i];
        let next = if i + 1 < bytes.len() {
            Some(bytes[i + 1])
        } else {
            None
        };

        match (b, next) {
            (b'q', Some(b'u')) => {
                stage1.push('k');
                i += 2;
            }
            (b'c', Some(b'h')) => {
                stage1.push('x');
                i += 2;
            }
            (b'l', Some(b'l')) => {
                stage1.push('i');
                i += 2;
            }
            (b'y', _) => {
                stage1.push('i');
                i += 1;
            }
            (b'v', _) => {
                stage1.push('b');
                i += 1;
            }
            (b'z', _) => {
                stage1.push('s');
                i += 1;
            }
            (b'w', _) => {
                stage1.push('u');
                i += 1;
            }
            (b'h', _) => {
                i += 1;
            }
            _ => {
                stage1.push(b as char);
                i += 1;
            }
        }
    }

    // Context-dependent `c` and `g` (runs after `y -> i` so `gym` -> `gim` -> `jim`)
    let s1 = stage1.as_bytes();
    let mut prev_out: Option<char> = None;
    let mut j = 0usize;
    while j < s1.len() {
        let b = s1[j];
        let next = if j + 1 < s1.len() {
            Some(s1[j + 1])
        } else {
            None
        };
        let mapped = match (b, next) {
            (b'c', Some(b'e' | b'i')) => 's',
            (b'c', _) => 'k',
            (b'g', Some(b'e' | b'i')) => 'j',
            _ => b as char,
        };
        if prev_out != Some(mapped) {
            out.push(mapped);
            prev_out = Some(mapped);
        }
        j += 1;
    }
}

#[inline]
fn char_mask(s: &str) -> u64 {
    let mut mask = 0u64;
    for &b in s.as_bytes() {
        match b {
            b'a'..=b'z' => mask |= 1u64 << (b - b'a'),
            b'0'..=b'9' => mask |= 1u64 << (26 + (b - b'0')),
            _ => {}
        }
    }
    mask
}

#[inline]
fn mask_compatible(q_mask: u64, q_pop: u32, cand_mask: u64) -> bool {
    if q_pop <= 2 {
        return (q_mask & cand_mask) != 0;
    }
    (q_mask & cand_mask).count_ones() * 3 >= q_pop * 2
}

#[inline]
fn is_stopword(tok: &str) -> bool {
    STOPWORDS.contains(&tok)
}

fn strip_stopwords(normalized: &str) -> String {
    let mut out = String::with_capacity(normalized.len());
    for tok in normalized.split_whitespace() {
        if !is_stopword(tok) {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(tok);
        }
    }
    if out.is_empty() {
        normalized.to_string()
    } else {
        out
    }
}

/// Zero-allocation single-row stack-backed ASCII Levenshtein similarity ratio in [0.0, 1.0].
fn levenshtein_ratio(a: &str, b: &str) -> f32 {
    if a == b {
        return 1.0;
    }
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let la = ab.len();
    let lb = bb.len();
    if la == 0 || lb == 0 {
        return 0.0;
    }
    let max_len = la.max(lb);

    // Quick length-difference lower bound
    if la.abs_diff(lb) * 2 > max_len {
        return 0.0;
    }

    let la_c = la.min(63);
    let lb_c = lb.min(63);
    let mut row = [0u16; 64];
    let mut j = 0usize;
    while j <= lb_c {
        row[j] = j as u16;
        j += 1;
    }

    let mut i = 0usize;
    while i < la_c {
        let ca = ab[i];
        let mut prev_diag = row[0];
        row[0] = (i + 1) as u16;
        let mut col = 0usize;
        while col < lb_c {
            let old = row[col + 1];
            let cost = u16::from(ca != bb[col]);
            let del = old + 1;
            let ins = row[col] + 1;
            let sub = prev_diag + cost;
            row[col + 1] = del.min(ins).min(sub);
            prev_diag = old;
            col += 1;
        }
        i += 1;
    }

    let dist = row[lb_c] as usize;
    (1.0 - (dist as f32 / la_c.max(lb_c) as f32)).max(0.0)
}

/// Zero-allocation stack-backed Dice bigram similarity in [0.0, 1.0].
fn bigram_dice(a: &str, b: &str) -> f32 {
    if a == b {
        return 1.0;
    }
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() < 2 || bb.len() < 2 {
        return 0.0;
    }
    let na = (ab.len() - 1).min(63);
    let nb = (bb.len() - 1).min(63);
    let mut used = [false; 64];
    let mut matches = 0usize;

    for i in 0..na {
        let b0 = ab[i];
        let b1 = ab[i + 1];
        for j in 0..nb {
            if !used[j] && bb[j] == b0 && bb[j + 1] == b1 {
                used[j] = true;
                matches += 1;
                break;
            }
        }
    }

    (2.0 * matches as f32) / ((na + nb) as f32)
}

#[derive(Debug, Clone)]
struct IndexedPhrase {
    raw: String,
    norm: String,
    phon: String,
    ns_phon: String,
    phon_mask: u64,
    ns_mask: u64,
    weight: f32,
}

#[derive(Debug, Clone)]
struct IndexedToken {
    norm: String,
    phon: String,
    mask: u64,
}

#[derive(Debug, Clone)]
struct IndexedLocation {
    location: TaxiLocation,
    phrases: Vec<IndexedPhrase>,
    tokens: Vec<IndexedToken>,
    all_mask: u64,
}

/// Pre-normalized phonetic search index for sub-millisecond Spanish fuzzy queries.
#[derive(Debug, Clone)]
pub struct SearchIndex {
    items: Vec<IndexedLocation>,
}

impl SearchIndex {
    pub fn build(locations: &[TaxiLocation]) -> Self {
        let mut items = Vec::with_capacity(locations.len());

        for loc in locations {
            let mut phrases = Vec::with_capacity(loc.aliases.len() + 2);
            let mut tokens: Vec<IndexedToken> = Vec::with_capacity(12);

            let mut add_tokens = |norm_str: &str| {
                for tok in norm_str.split_whitespace() {
                    if !tokens.iter().any(|existing| existing.norm == tok) {
                        let phon = phonetic_es(tok);
                        let mask = char_mask(&phon);
                        tokens.push(IndexedToken {
                            norm: tok.to_string(),
                            phon,
                            mask,
                        });
                    }
                }
            };

            let name_norm = normalize_basic(&loc.nombre);
            if !name_norm.is_empty() {
                add_tokens(&name_norm);
                let name_phon = phonetic_es(&name_norm);
                let name_ns_phon = phonetic_es(&strip_stopwords(&name_norm));
                let phon_mask = char_mask(&name_phon);
                let ns_mask = char_mask(&name_ns_phon);
                phrases.push(IndexedPhrase {
                    raw: loc.nombre.clone(),
                    norm: name_norm,
                    phon: name_phon,
                    ns_phon: name_ns_phon,
                    phon_mask,
                    ns_mask,
                    weight: 1.0,
                });
            }

            for alias in &loc.aliases {
                let a_norm = normalize_basic(alias);
                if a_norm.is_empty() {
                    continue;
                }
                add_tokens(&a_norm);
                let a_phon = phonetic_es(&a_norm);
                let a_ns_phon = phonetic_es(&strip_stopwords(&a_norm));
                let phon_mask = char_mask(&a_phon);
                let ns_mask = char_mask(&a_ns_phon);
                phrases.push(IndexedPhrase {
                    raw: alias.clone(),
                    norm: a_norm,
                    phon: a_phon,
                    ns_phon: a_ns_phon,
                    phon_mask,
                    ns_mask,
                    weight: 1.0,
                });
            }

            let reg_norm = normalize_basic(&loc.region);
            if !reg_norm.is_empty() {
                add_tokens(&reg_norm);
                let reg_phon = phonetic_es(&reg_norm);
                let reg_ns_phon = phonetic_es(&strip_stopwords(&reg_norm));
                let phon_mask = char_mask(&reg_phon);
                let ns_mask = char_mask(&reg_ns_phon);
                phrases.push(IndexedPhrase {
                    raw: loc.region.clone(),
                    norm: reg_norm,
                    phon: reg_phon,
                    ns_phon: reg_ns_phon,
                    phon_mask,
                    ns_mask,
                    weight: 0.80,
                });
            }

            let mut all_mask = 0u64;
            for p in &phrases {
                all_mask |= p.phon_mask;
            }
            for t in &tokens {
                all_mask |= t.mask;
            }

            items.push(IndexedLocation {
                location: loc.clone(),
                phrases,
                tokens,
                all_mask,
            });
        }

        Self { items }
    }

    pub fn search(&self, query: &str, categoria: Option<&str>, limit: usize) -> Vec<SearchHit> {
        let cat_filter = categoria
            .map(str::trim)
            .filter(|c| !c.is_empty() && !c.eq_ignore_ascii_case("todos"));

        let q_norm = normalize_basic(query);
        if q_norm.is_empty() {
            let mut hits: Vec<SearchHit> = self
                .items
                .iter()
                .filter(|it| {
                    cat_filter.is_none_or(|c| it.location.categoria.eq_ignore_ascii_case(c))
                })
                .map(|it| SearchHit {
                    location: it.location.clone(),
                    score: if it.location.destacado { 100.0 } else { 50.0 },
                    matched_on: "destacado".to_string(),
                })
                .collect();
            hits.sort_by(|a, b| {
                b.location
                    .destacado
                    .cmp(&a.location.destacado)
                    .then_with(|| a.location.nombre.cmp(&b.location.nombre))
            });
            hits.truncate(limit);
            return hits;
        }

        let q_phon = phonetic_es(&q_norm);
        let q_ns_norm = strip_stopwords(&q_norm);
        let q_ns_phon = phonetic_es(&q_ns_norm);
        let q_phon_mask = char_mask(&q_phon);
        let q_phon_pop = q_phon_mask.count_ones();
        let q_ns_mask = char_mask(&q_ns_phon);
        let q_ns_pop = q_ns_mask.count_ones();

        let q_all_tokens: Vec<(String, String, u64, u32)> = q_norm
            .split_whitespace()
            .map(|t| {
                let p = phonetic_es(t);
                let m = char_mask(&p);
                (t.to_string(), p, m, m.count_ones())
            })
            .collect();
        let q_ns_tokens: Vec<(String, String, u64, u32)> = q_ns_norm
            .split_whitespace()
            .map(|t| {
                let p = phonetic_es(t);
                let m = char_mask(&p);
                (t.to_string(), p, m, m.count_ones())
            })
            .collect();

        let mut hits = Vec::with_capacity(limit.min(32));

        for item in &self.items {
            if let Some(cat) = cat_filter {
                if !item.location.categoria.eq_ignore_ascii_case(cat) {
                    continue;
                }
            }

            // Ultra-fast 1-cycle rejection if location shares fewer than half of query letters
            if !mask_compatible(q_ns_mask, q_ns_pop, item.all_mask) {
                continue;
            }

            let mut best_score = 0.0f32;
            let mut matched_on: &str = "";

            for phrase in &item.phrases {
                let s = phrase_score(
                    &q_norm,
                    &q_phon,
                    &q_ns_norm,
                    &q_ns_phon,
                    q_phon_mask,
                    q_phon_pop,
                    q_ns_mask,
                    q_ns_pop,
                    phrase,
                    best_score / phrase.weight.max(0.1),
                ) * phrase.weight;
                if s > best_score {
                    best_score = s;
                    matched_on = &phrase.raw;
                    if best_score >= 100.0 {
                        break;
                    }
                }
            }

            if best_score < 99.0 {
                let s_tok_ns = score_tokens(&q_ns_tokens, &item.tokens);
                if s_tok_ns > best_score {
                    best_score = s_tok_ns;
                    if matched_on.is_empty() {
                        matched_on = &item.location.nombre;
                    }
                }
                if q_ns_tokens.len() < 2
                    && q_all_tokens.len() != q_ns_tokens.len()
                    && best_score < 99.0
                {
                    let s_tok_all = score_tokens(&q_all_tokens, &item.tokens);
                    if s_tok_all > best_score {
                        best_score = s_tok_all;
                        if matched_on.is_empty() {
                            matched_on = &item.location.nombre;
                        }
                    }
                }
            }

            if best_score < 42.0 {
                continue;
            }

            if item.location.destacado {
                best_score += 2.5;
            }
            if item.location.user_added {
                best_score += 0.5;
            }

            hits.push(SearchHit {
                location: item.location.clone(),
                score: (best_score * 10.0).round() / 10.0,
                matched_on: matched_on.to_string(),
            });
        }

        hits.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| b.location.destacado.cmp(&a.location.destacado))
                .then_with(|| a.location.nombre.cmp(&b.location.nombre))
        });
        hits.truncate(limit);
        hits
    }
}

#[allow(clippy::too_many_arguments)]
fn phrase_score(
    q_norm: &str,
    q_phon: &str,
    q_ns_norm: &str,
    q_ns_phon: &str,
    q_phon_mask: u64,
    q_phon_pop: u32,
    q_ns_mask: u64,
    q_ns_pop: u32,
    phrase: &IndexedPhrase,
    current_best: f32,
) -> f32 {
    if phrase.norm.is_empty() {
        return 0.0;
    }
    if phrase.norm == q_norm || (!q_ns_norm.is_empty() && phrase.norm == q_ns_norm) {
        return 100.0;
    }
    if phrase.phon == q_phon {
        return 97.0;
    }
    if !q_ns_phon.is_empty() && phrase.ns_phon == q_ns_phon {
        return 96.0;
    }

    let mut best = 0.0f32;

    if phrase.norm.starts_with(q_norm) {
        let ratio = (q_norm.len() as f32 / phrase.norm.len() as f32).min(1.0);
        best = best.max(93.0 + 4.0 * ratio);
    }
    if phrase.phon.starts_with(q_phon) {
        let ratio = (q_phon.len() as f32 / phrase.phon.len() as f32).min(1.0);
        best = best.max(92.0 + 4.0 * ratio);
    }
    if !q_ns_phon.is_empty() && phrase.ns_phon.starts_with(q_ns_phon) {
        let ratio = (q_ns_phon.len() as f32 / phrase.ns_phon.len() as f32).min(1.0);
        best = best.max(91.0 + 3.5 * ratio);
    }

    if best >= 91.0 || current_best >= 90.0 {
        return best;
    }

    if phrase.norm.contains(q_norm) {
        let ratio = (q_norm.len() as f32 / phrase.norm.len() as f32).min(1.0);
        best = best.max(86.0 + 4.0 * ratio);
    } else if phrase.phon.contains(q_phon) {
        let ratio = (q_phon.len() as f32 / phrase.phon.len() as f32).min(1.0);
        best = best.max(85.0 + 4.0 * ratio);
    } else if !q_ns_phon.is_empty() && phrase.ns_phon.contains(q_ns_phon) {
        let ratio = (q_ns_phon.len() as f32 / phrase.ns_phon.len() as f32).min(1.0);
        best = best.max(84.0 + 3.5 * ratio);
    }

    if best >= 88.0 || current_best >= 88.0 {
        return best;
    }

    if mask_compatible(q_phon_mask, q_phon_pop, phrase.phon_mask) {
        let lev = levenshtein_ratio(q_phon, &phrase.phon);
        let sim = if (0.45..0.85).contains(&lev) {
            lev.max(bigram_dice(q_phon, &phrase.phon))
        } else {
            lev
        };
        best = best.max(sim * 88.0);
    }

    if !q_ns_phon.is_empty()
        && q_ns_phon != q_phon
        && mask_compatible(q_ns_mask, q_ns_pop, phrase.ns_mask)
    {
        let lev = levenshtein_ratio(q_ns_phon, &phrase.ns_phon);
        let sim = if (0.45..0.85).contains(&lev) {
            lev.max(bigram_dice(q_ns_phon, &phrase.ns_phon))
        } else {
            lev
        };
        best = best.max(sim * 87.0);
    }

    best
}

fn token_similarity(
    qt_norm: &str,
    qt_phon: &str,
    qt_mask: u64,
    qt_pop: u32,
    cand: &IndexedToken,
) -> f32 {
    if qt_norm == cand.norm {
        return 100.0;
    }
    if qt_phon == cand.phon {
        return 97.0;
    }
    if qt_norm.len() >= 3 && cand.norm.starts_with(qt_norm) {
        let ratio = (qt_norm.len() as f32 / cand.norm.len() as f32).min(1.0);
        return 91.0 + 5.0 * ratio;
    }
    if qt_phon.len() >= 3 && cand.phon.starts_with(qt_phon) {
        let ratio = (qt_phon.len() as f32 / cand.phon.len() as f32).min(1.0);
        return 90.0 + 5.0 * ratio;
    }
    if !mask_compatible(qt_mask, qt_pop, cand.mask) {
        return 0.0;
    }
    let lev = levenshtein_ratio(qt_phon, &cand.phon);
    let sim = if (0.45..0.85).contains(&lev) {
        lev.max(bigram_dice(qt_phon, &cand.phon))
    } else {
        lev
    };
    sim * 90.0
}

fn score_tokens(q_tokens: &[(String, String, u64, u32)], cand_tokens: &[IndexedToken]) -> f32 {
    if q_tokens.is_empty() || cand_tokens.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0f32;
    let mut min_tok = 100.0f32;
    for (qn, qp, qm, qpop) in q_tokens {
        let mut best_t = 0.0f32;
        for ct in cand_tokens {
            let s = token_similarity(qn, qp, *qm, *qpop, ct);
            if s > best_t {
                best_t = s;
                if best_t >= 100.0 {
                    break;
                }
            }
        }
        sum += best_t;
        if best_t < min_tok {
            min_tok = best_t;
        }
    }
    let mut avg = sum / q_tokens.len() as f32;
    if q_tokens.len() >= 2 {
        if min_tok >= 72.0 {
            avg += 2.0;
        } else if min_tok < 40.0 {
            avg *= 0.72;
        }
    }
    avg.min(99.0)
}

pub fn search_locations(
    locations: &[TaxiLocation],
    query: &str,
    categoria: Option<&str>,
    limit: usize,
) -> Vec<SearchHit> {
    SearchIndex::build(locations).search(query, categoria, limit)
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::data_store::DEFAULT_TAXI_JSON;

    fn load_locations() -> Vec<TaxiLocation> {
        serde_json::from_str(DEFAULT_TAXI_JSON).expect("taxi_locations.json valido")
    }

    #[test]
    fn resolves_all_ten_spanish_typos_as_number_one() {
        let locs = load_locations();
        assert!(locs.len() >= 217);
        let index = SearchIndex::build(&locs);

        let cases: &[(&str, &[&str])] = &[
            (
                "labadero de ganto",
                &["lavadero-idlewood-ganton", "lavadero-ls"],
            ),
            ("jim ganto", &["gym-de-ganton"]),
            ("mongomeri", &["montgomery"]),
            ("al sainz", &["hospital-all-saints-hpc"]),
            ("bluberi", &["blueberry-mecanicos-granja"]),
            ("piseria", &["pizzeria-de-idlewood-well-stacked-pizza"]),
            ("el kebrados", &["el-quebrados"]),
            ("kantera", &["cantera-hunter-quarry-minero"]),
            ("sentro komersial", &["centro-comercial-verona-mall"]),
            ("ospita yeferson", &["hospital-jefferson-county-general"]),
        ];

        for (query, expected_ids) in cases {
            let hits = index.search(query, None, 5);
            assert!(!hits.is_empty(), "Sin resultados para consulta '{query}'");
            let top = &hits[0];
            assert!(
                expected_ids.contains(&top.location.id.as_str()),
                "Consulta '{query}' devolvio '{}' ({}, score={}) en lugar de {:?}",
                top.location.id,
                top.location.nombre,
                top.score,
                expected_ids
            );
        }
    }

    #[test]
    fn search_executes_under_five_milliseconds() {
        let locs = load_locations();
        let index = SearchIndex::build(&locs);
        let queries = [
            "labadero de ganto",
            "ospita yeferson",
            "sentro komersial",
            "llevame al banco",
            "jim ganto",
        ];

        // Warm-up to avoid first-call cold cache jitter during parallel debug tests
        let _ = index.search("hpc", None, 5);

        for q in queries {
            let mut samples = [0.0f64; 3];
            let mut top_id = String::new();
            for s in &mut samples {
                let t0 = Instant::now();
                let hits = index.search(q, None, 12);
                *s = t0.elapsed().as_secs_f64() * 1000.0;
                assert!(!hits.is_empty());
                top_id = hits[0].location.id.clone();
            }
            samples.sort_by(|a, b| a.total_cmp(b));
            let median_ms = samples[1];
            println!("[bench] query='{q}' -> {top_id} (median {median_ms:.2} ms)");
            assert!(
                median_ms < 5.0,
                "Busqueda '{q}' tardo {median_ms:.2} ms (limite 5 ms)"
            );
        }
    }
}
