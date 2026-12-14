//! Nomes pela voz (ADR 0031): o grupo da diarização que soa como alguém que
//! você já nomeou ganha esse nome como **sugestão** na Biblioteca.
//!
//! ```text
//!  impressões das vozes conhecidas ──centroid──► uma por nome
//!                                                    │
//!  impressão de cada grupo da reunião ──suggest──────┴──► nome, ou nada
//! ```
//!
//! Puro: as impressões são vetores, a regra é uma função, e os testes rodam
//! com vetores sintéticos. Quem calcula as impressões é o `isper-diarize`;
//! quem as guarda é o [`crate::store`]; quem junta tudo no passe final é o app.
//!
//! O que nunca acontece: nome abaixo do limiar, nome sem folga sobre o
//! segundo mais parecido, o mesmo nome em dois grupos, nome para um grupo
//! que o Teams já nomeou, ou um nome que o Teams deu a outro grupo.

use std::collections::{HashMap, HashSet};

use crate::meeting::Speaker;

/// Semelhança mínima (cosseno) entre o grupo e a voz conhecida.
///
/// Medido em 13/12/2026 com o exemplo `limiar_vozes` do `isper-cli` sobre o
/// LibriSpeech test-clean (40 vozes, cada uma em capítulos gravados em dias
/// diferentes; ver a ADR 0031). Biblioteca de 15 vozes, 85 trechos delas e
/// 189 de vozes desconhecidas, com margem 0,10:
///
/// ```text
///                  limiar 0,60            limiar 0,65
///                  certo  estranho aceito  certo  estranho aceito
/// limpo, 10 s      96,5%   0               87,1%   0
/// limpo, 20 s     100,0%   0               98,8%   0
/// Opus 16k, 10 s   94,1%   3               90,6%   0
/// Opus 16k, 20 s  100,0%   5               97,6%   0
/// ```
///
/// Nenhum nome caiu na pessoa errada entre as conhecidas; o risco é a voz
/// de fora. A 0,65 nenhuma passou, mesmo comprimida como numa chamada. A
/// biblioteca medida tinha até 4 impressões por voz; com uma só (o primeiro
/// nome dado), valem os pares: até 0,04% das vozes diferentes passam.
pub const THRESHOLD: f32 = 0.65;

/// Folga mínima sobre o segundo nome mais parecido. No LibriSpeech quase
/// não decide nada (as vozes são bem distintas); fica pela voz parecida de
/// verdade, como a de irmãos.
pub const MARGIN: f32 = 0.1;

/// Segundos de fala abaixo dos quais a impressão do grupo não é guardada nem
/// ganha sugestão. Com 5 s a voz comprimida já deixa passar estranhos a
/// 0,60, e a 0,65 acerta só 55%.
pub const MIN_SECS: f32 = 10.0;

/// Quantas impressões de um nome entram na voz dele: as mais recentes.
pub const MAX_PRINTS_PER_NAME: usize = 5;

/// Os parâmetros da regra, para calibrar sem recompilar
/// (`ISPER_VOICE_THRESHOLD`, `ISPER_VOICE_MARGIN`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rules {
    /// Semelhança mínima ([`THRESHOLD`]).
    pub threshold: f32,
    /// Folga mínima sobre o segundo nome ([`MARGIN`]).
    pub margin: f32,
    /// Fala mínima do grupo ([`MIN_SECS`]).
    pub min_secs: f32,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            threshold: THRESHOLD,
            margin: MARGIN,
            min_secs: MIN_SECS,
        }
    }
}

impl Rules {
    /// Os padrões, com o limiar e a margem do ambiente quando houver.
    pub fn from_env() -> Self {
        let read = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f32>().ok());
        let d = Self::default();
        Self {
            threshold: read("ISPER_VOICE_THRESHOLD").unwrap_or(d.threshold),
            margin: read("ISPER_VOICE_MARGIN").unwrap_or(d.margin),
            min_secs: d.min_secs,
        }
    }
}

/// Uma voz conhecida: o nome e o centroide das impressões dele.
#[derive(Debug, Clone, PartialEq)]
pub struct KnownVoice {
    /// O nome como foi dado (a grafia mais recente).
    pub name: String,
    /// O centroide normalizado das impressões dele.
    pub centroid: Vec<f32>,
}

/// Um grupo da reunião: o rótulo ("Participante N"), a impressão e quantos
/// segundos de fala entraram nela.
#[derive(Debug, Clone, Copy)]
pub struct Group<'a> {
    /// O rótulo das falas do grupo.
    pub label: &'a str,
    /// A impressão de voz do grupo.
    pub vector: &'a [f32],
    /// Segundos de fala na impressão.
    pub secs: f32,
}

/// O que a sugestão fez, para o log — só números (ADR 0027).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Report {
    /// Vozes conhecidas.
    pub known: usize,
    /// Grupos com impressão.
    pub groups: usize,
    /// Grupos que ganharam um nome.
    pub suggested: usize,
    /// Grupos que queriam um nome que outro grupo também queria.
    pub disputed: usize,
    /// Grupos abaixo do limiar ou sem folga.
    pub below: usize,
}

/// O rótulo é um dos que o ISPer dá sozinho ("Eu", "Participantes",
/// "Participante N"), e não um nome que alguém deu ou confirmou.
pub fn is_generic_label(label: &str) -> bool {
    let label = label.trim();
    label == Speaker::Me.label()
        || label == Speaker::Others.label()
        || label
            .strip_prefix("Participante ")
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Cosseno entre dois vetores; 0 com tamanhos diferentes ou vetor nulo.
pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let nb = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na * nb)
    }
}

/// A média das impressões normalizadas, normalizada de novo. `None` sem
/// impressão, com tamanhos diferentes ou com tudo nulo.
pub fn centroid<V: AsRef<[f32]>>(vectors: &[V]) -> Option<Vec<f32>> {
    let dim = vectors.first()?.as_ref().len();
    if dim == 0 || vectors.iter().any(|v| v.as_ref().len() != dim) {
        return None;
    }
    let mut sum = vec![0.0f32; dim];
    for v in vectors {
        let v = v.as_ref();
        let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        if n > 0.0 {
            for (s, x) in sum.iter_mut().zip(v) {
                *s += x / n;
            }
        }
    }
    let n = sum.iter().map(|x| x * x).sum::<f32>().sqrt();
    (n > 0.0).then(|| sum.into_iter().map(|x| x / n).collect())
}

/// As vozes conhecidas a partir das impressões guardadas `(nome, vetor)`, da
/// mais recente para a mais antiga: até [`MAX_PRINTS_PER_NAME`] por nome,
/// juntando nomes que só mudam na caixa (fica a grafia mais recente).
pub fn known_voices<V: AsRef<[f32]>>(newest_first: &[(String, V)]) -> Vec<KnownVoice> {
    let mut order: Vec<String> = Vec::new();
    let mut by_name: HashMap<String, (String, Vec<&[f32]>)> = HashMap::new();
    for (name, v) in newest_first {
        let name = name.trim();
        if name.is_empty() || is_generic_label(name) {
            continue;
        }
        let key = name.to_lowercase();
        let entry = by_name.entry(key.clone()).or_insert_with(|| {
            order.push(key);
            (name.to_string(), Vec::new())
        });
        if entry.1.len() < MAX_PRINTS_PER_NAME {
            entry.1.push(v.as_ref());
        }
    }
    order
        .into_iter()
        .filter_map(|key| {
            let (name, vectors) = by_name.remove(&key)?;
            Some(KnownVoice {
                name,
                centroid: centroid(&vectors)?,
            })
        })
        .collect()
}

/// O nome sugerido para cada grupo que passa na regra: `(rótulo, nome)`.
///
/// `taken` são os nomes que o Teams já deu nesta reunião (comparados sem
/// caixa): nenhum grupo os recebe pela voz. Os grupos que o Teams nomeou não
/// devem estar em `groups`.
pub fn suggest(
    groups: &[Group<'_>],
    known: &[KnownVoice],
    taken: &[&str],
    rules: &Rules,
) -> (Vec<(String, String)>, Report) {
    let taken: HashSet<String> = taken.iter().map(|n| n.trim().to_lowercase()).collect();
    let candidates: Vec<&KnownVoice> = known
        .iter()
        .filter(|k| !taken.contains(&k.name.to_lowercase()))
        .collect();
    let mut report = Report {
        known: known.len(),
        groups: groups.len(),
        ..Report::default()
    };
    // nome (sem caixa) → os grupos que o querem
    let mut claims: HashMap<String, Vec<(usize, &str)>> = HashMap::new();
    for (i, g) in groups.iter().enumerate() {
        if g.secs < rules.min_secs || candidates.is_empty() {
            continue;
        }
        let mut scores: Vec<(f32, &str)> = candidates
            .iter()
            .map(|k| (cosine(g.vector, &k.centroid), k.name.as_str()))
            .collect();
        scores.sort_by(|a, b| b.0.total_cmp(&a.0));
        let (best, name) = scores[0];
        let second = scores.get(1).map_or(f32::NEG_INFINITY, |s| s.0);
        if best < rules.threshold || best - second < rules.margin {
            report.below += 1;
            continue;
        }
        claims
            .entry(name.to_lowercase())
            .or_default()
            .push((i, name));
    }
    let mut out: Vec<(usize, String, String)> = Vec::new();
    for (_, who) in claims {
        if let [(i, name)] = who.as_slice() {
            out.push((*i, groups[*i].label.to_string(), (*name).to_string()));
        } else {
            report.disputed += who.len();
        }
    }
    out.sort_by_key(|(i, _, _)| *i);
    report.suggested = out.len();
    (out.into_iter().map(|(_, l, n)| (l, n)).collect(), report)
}

/// O que o Teams já disse nesta reunião, a partir das falas `(rótulo, nome
/// detectado)`: os rótulos que ele nomeou (a voz não mexe neles) e os nomes
/// que ele deu (a voz não os repete em outro grupo).
pub fn teams_context<'a>(rows: &[(&'a str, Option<&'a str>)]) -> (HashSet<&'a str>, Vec<&'a str>) {
    let mut labels = HashSet::new();
    let mut names: Vec<&str> = Vec::new();
    for (label, name) in rows {
        if let Some(n) = name.map(str::trim).filter(|n| !n.is_empty()) {
            labels.insert(*label);
            if !names.contains(&n) {
                names.push(n);
            }
        }
    }
    (labels, names)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Um vetor unitário "perto" do eixo `axis`: `1 - noise` nele e `noise`
    /// no eixo seguinte. Duas vozes diferentes = eixos diferentes.
    fn voice(axis: usize, noise: f32) -> Vec<f32> {
        let mut v = vec![0.0; 8];
        v[axis] = 1.0 - noise;
        v[(axis + 1) % 8] = noise;
        v
    }

    fn known(name: &str, axis: usize) -> KnownVoice {
        KnownVoice {
            name: name.into(),
            centroid: centroid(&[voice(axis, 0.0)]).unwrap(),
        }
    }

    fn group<'a>(label: &'a str, v: &'a [f32]) -> Group<'a> {
        Group {
            label,
            vector: v,
            secs: 20.0,
        }
    }

    #[test]
    fn rotulo_generico_nao_e_nome() {
        assert!(is_generic_label("Participante 3"));
        assert!(is_generic_label("Participantes"));
        assert!(is_generic_label("Eu"));
        assert!(!is_generic_label("Participante"));
        assert!(!is_generic_label("Participante X"));
        assert!(!is_generic_label("Ana"));
    }

    #[test]
    fn cosseno_de_tamanhos_diferentes_ou_nulo_e_zero() {
        assert_eq!(cosine(&[1.0, 0.0], &[1.0, 0.0, 0.0]), 0.0);
        assert_eq!(cosine(&[0.0, 0.0], &[1.0, 0.0]), 0.0);
        assert!((cosine(&[1.0, 1.0], &[2.0, 2.0]) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn centroide_pesa_cada_impressao_igual_e_sai_unitario() {
        // a escala de uma impressão não pode puxar o centroide
        let c = centroid(&[vec![10.0, 0.0], vec![0.0, 1.0]]).unwrap();
        assert!((c[0] - c[1]).abs() < 1e-6);
        assert!((c.iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 1e-5);
        assert!(centroid(&[vec![1.0], vec![1.0, 2.0]]).is_none());
        assert!(centroid::<Vec<f32>>(&[]).is_none());
    }

    #[test]
    fn voz_conhecida_junta_caixa_e_limita_as_recentes() {
        let rows: Vec<(String, Vec<f32>)> = vec![
            ("Ana".into(), voice(0, 0.0)),
            ("ana".into(), voice(0, 0.1)),
            ("Participante 2".into(), voice(5, 0.0)),
            ("Bruno".into(), voice(2, 0.0)),
        ];
        let k = known_voices(&rows);
        assert_eq!(k.len(), 2, "o rótulo genérico não é voz conhecida");
        assert_eq!(k[0].name, "Ana", "a grafia mais recente");
        let many: Vec<(String, Vec<f32>)> = (0..9)
            .map(|i| ("Ana".into(), voice(if i < 5 { 0 } else { 4 }, 0.0)))
            .collect();
        let k = known_voices(&many);
        assert!(
            cosine(&k[0].centroid, &voice(0, 0.0)) > 0.99,
            "só as 5 mais recentes"
        );
    }

    #[test]
    fn grupo_parecido_ganha_o_nome() {
        let g = voice(0, 0.2);
        let (out, r) = suggest(
            &[group("Participante 1", &g)],
            &[known("Ana", 0), known("Bruno", 3)],
            &[],
            &Rules::default(),
        );
        assert_eq!(out, vec![("Participante 1".into(), "Ana".into())]);
        assert_eq!(r.suggested, 1);
    }

    #[test]
    fn abaixo_do_limiar_ou_sem_folga_fica_sem_nome() {
        // a meio caminho de duas vozes: passa do limiar, mas sem folga
        let meio = centroid(&[voice(0, 0.0), voice(1, 0.0)]).unwrap();
        let (out, r) = suggest(
            &[group("Participante 1", &meio)],
            &[known("Ana", 0), known("Bruno", 1)],
            &[],
            &Rules {
                threshold: 0.5,
                ..Rules::default()
            },
        );
        assert!(out.is_empty());
        assert_eq!(r.below, 1);
        // uma voz que ninguém conhece
        let estranha = voice(6, 0.0);
        let (out, _) = suggest(
            &[group("Participante 2", &estranha)],
            &[known("Ana", 0)],
            &[],
            &Rules::default(),
        );
        assert!(out.is_empty());
    }

    #[test]
    fn pouca_fala_nao_entra() {
        let g = voice(0, 0.0);
        let curto = Group {
            secs: MIN_SECS - 1.0,
            ..group("Participante 1", &g)
        };
        let (out, r) = suggest(&[curto], &[known("Ana", 0)], &[], &Rules::default());
        assert!(out.is_empty());
        assert_eq!(r.suggested + r.below, 0);
    }

    #[test]
    fn nome_disputado_por_dois_grupos_nao_fica_com_nenhum() {
        let a = voice(0, 0.05);
        let b = voice(0, 0.1);
        let c = voice(3, 0.0);
        let (out, r) = suggest(
            &[
                group("Participante 1", &a),
                group("Participante 2", &b),
                group("Participante 3", &c),
            ],
            &[known("Ana", 0), known("Bruno", 3)],
            &[],
            &Rules::default(),
        );
        assert_eq!(out, vec![("Participante 3".into(), "Bruno".into())]);
        assert_eq!(r.disputed, 2);
    }

    #[test]
    fn nome_que_o_teams_deu_nao_vai_para_outro_grupo() {
        let g = voice(0, 0.0);
        let (out, _) = suggest(
            &[group("Participante 2", &g)],
            &[known("Ana", 0)],
            &["ana"],
            &Rules::default(),
        );
        assert!(out.is_empty());
    }

    #[test]
    fn sem_voz_conhecida_nada_acontece() {
        let g = voice(0, 0.0);
        let (out, r) = suggest(&[group("Participante 1", &g)], &[], &[], &Rules::default());
        assert!(out.is_empty());
        assert_eq!(
            r,
            Report {
                groups: 1,
                ..Report::default()
            }
        );
    }

    #[test]
    fn contexto_do_teams_diz_rotulos_e_nomes() {
        let rows = [
            ("Participante 1", Some("Ana")),
            ("Participante 1", None),
            ("Participante 2", Some(" ")),
            ("Participante 3", Some("Ana")),
        ];
        let (labels, names) = teams_context(&rows);
        assert!(labels.contains("Participante 1") && labels.contains("Participante 3"));
        assert!(!labels.contains("Participante 2"), "nome vazio não conta");
        assert_eq!(names, vec!["Ana"]);
    }
}
