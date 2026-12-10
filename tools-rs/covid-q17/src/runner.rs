//! `main()`, Method 2 (`t_protocol`, `t_full`, `run_mafft_iqtree`) and Method 3 of tools/q17_run.py.

use crate::kmer::{canonical_kmers, jaccard, mash_distance, neighbor_joining, py_sum, K};
use crate::tree::{assess_tree, put};
use crate::{clock, sha256};
use covid_pairwise_identity::py_space;
use covid_test01::core::*;
use covid_test01::py::{dumps, float_repr, list_repr, parse_json, str_repr, J};
use covid_test01::runner::exec;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// How a step failed: `Exit` is Python's `SystemExit` (the only error `run_mafft_iqtree` catches);
/// `Fatal` is any other exception (a traceback in Python).
#[derive(Debug)]
pub enum Fail {
    Exit(String),
    Fatal(String),
}
impl From<String> for Fail {
    fn from(s: String) -> Self {
        Fail::Fatal(s)
    }
}
impl From<&str> for Fail {
    fn from(s: &str) -> Self {
        Fail::Fatal(s.to_string())
    }
}
type F<T> = Result<T, Fail>;

fn exit<T>(m: String) -> F<T> {
    Err(Fail::Exit(m))
}
fn io<T, E: std::fmt::Display>(r: Result<T, E>, what: &Path) -> F<T> {
    r.map_err(|e| Fail::Fatal(format!("{}: {e}", what.display())))
}

pub struct Log(File);
impl Log {
    fn w(&mut self, s: &str) -> F<()> {
        self.0
            .write_all(s.as_bytes())
            .map_err(|e| Fail::Fatal(e.to_string()))
    }
}

fn s(x: &str) -> String {
    x.to_string()
}

/// `run()` of tools/test01_run.py: nice 19 once, log argv/cwd/stdout/stderr/exit, SystemExit on non-zero.
fn run(cmd: &[String], cwd: &Path, log: &mut Log) -> F<covid_test01::runner::Out> {
    let full: Vec<String> = if cmd.first().map(String::as_str) == Some("nice") {
        cmd.to_vec()
    } else {
        ["nice", "-n", "19"]
            .iter()
            .map(|x| s(x))
            .chain(cmd.iter().cloned())
            .collect()
    };
    log.w(&format!("$ {}\n# cwd={}\n", full.join(" "), cwd.display()))?;
    let p = exec(&full, cwd)?;
    for t in [&p.stdout, &p.stderr] {
        if !t.is_empty() {
            log.w(t)?;
            if !t.ends_with('\n') {
                log.w("\n")?;
            }
        }
    }
    log.w(&format!("# exit={}\n", p.code))?;
    if p.code != 0 {
        return exit(format!(
            "command failed ({}): {}\n{}",
            p.code,
            cmd.join(" "),
            p.stderr
        ));
    }
    Ok(p)
}

/// Python `repr()` of a JSON value.
fn py_repr(v: &J) -> String {
    match v {
        J::Null => s("None"),
        J::Bool(b) => s(if *b { "True" } else { "False" }),
        J::Int(i) => i.to_string(),
        J::Float(f) => float_repr(*f),
        J::Str(x) => str_repr(x),
        J::List(l) => format!("[{}]", l.iter().map(py_repr).collect::<Vec<_>>().join(", ")),
        J::Obj(kv) => format!(
            "{{{}}}",
            kv.iter()
                .map(|(k, v)| format!("{}: {}", str_repr(k), py_repr(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// Python `str()` of a JSON value.
fn py_str(v: &J) -> String {
    match v {
        J::Str(x) => x.clone(),
        o => py_repr(o),
    }
}

fn key<'a>(j: &'a J, k: &str) -> F<&'a J> {
    match j {
        J::Obj(_) => j
            .get(k)
            .ok_or_else(|| Fail::Fatal(format!("KeyError: {}", str_repr(k)))),
        _ => Err(Fail::Fatal(format!(
            "TypeError: cannot index {} with {}",
            py_repr(j),
            str_repr(k)
        ))),
    }
}

fn get<'a>(j: &'a J, k: &str) -> &'a J {
    j.get(k).unwrap_or(&J::Null)
}

fn strs(v: &J, what: &str) -> F<Vec<String>> {
    let items: Vec<J> = match v {
        J::List(l) => l.clone(),
        J::Obj(kv) => kv.iter().map(|(_, v)| v.clone()).collect(),
        J::Null => vec![],
        _ => return Err(format!("unsupported {what}: {}", py_repr(v)).into()),
    };
    items
        .into_iter()
        .map(|x| match x {
            J::Str(t) => Ok(t),
            o => Err(Fail::Fatal(format!(
                "unsupported {what} entry: {}",
                py_repr(&o)
            ))),
        })
        .collect()
}

fn sorted_repr(v: &[String]) -> String {
    let mut x = v.to_vec();
    x.sort();
    list_repr(&x)
}

fn uniq(v: &[String]) -> bool {
    v.iter().collect::<HashSet<_>>().len() == v.len()
}

/// `validate_selection()`: refuse to score if selection.json does not match the frozen pins.
pub fn validate_selection(sel: &J, pins: &J) -> F<()> {
    let query = get(sel, "query");
    let pq = key(pins, "query")?;
    let pin_query = match pq {
        J::List(l) => l.first().ok_or("IndexError: list index out of range")?,
        o => o,
    };
    if query != pin_query {
        return exit(format!(
            "selection query {} != pin {}",
            py_repr(query),
            py_repr(pin_query)
        ));
    }
    let cov_j = get(sel, "cov");
    let cov_j = if cov_j.truthy() {
        cov_j.clone()
    } else {
        J::Obj(vec![])
    };
    let cov_accs = strs(&cov_j, "S_cov")?;
    let pin_cov = strs(key(pins, "s_cov")?, "s_cov pin")?;
    let a: HashSet<&String> = cov_accs.iter().collect();
    let b: HashSet<&String> = pin_cov.iter().collect();
    if a != b {
        return exit(format!(
            "selection S_cov {} != pins {}",
            sorted_repr(&cov_accs),
            sorted_repr(&pin_cov)
        ));
    }
    if !uniq(&cov_accs) {
        return exit(s("selection S_cov accessions are not unique"));
    }
    let og = get(sel, "outgroup");
    let pin_og = key(pins, "outgroup")?;
    if og != pin_og {
        return exit(format!(
            "selection outgroup {} != pin {}",
            py_repr(og),
            py_repr(pin_og)
        ));
    }
    let mut flu: Vec<J> = Vec::new();
    for k in ["flu_a", "flu_b"] {
        let v = get(sel, k);
        if v.truthy() {
            flu.extend(v.as_list().ok_or("unsupported flu list")?.iter().cloned());
        }
    }
    if flu.len() != 7 {
        return exit(format!(
            "selection must have 7 influenza genomes, got {}",
            flu.len()
        ));
    }
    let mut flu_accs = Vec::new();
    for g in &flu {
        let segs_j = get(g, "segs");
        let segs: &[J] = if segs_j.truthy() {
            segs_j.as_list().ok_or("unsupported segs")?
        } else {
            &[]
        };
        if segs.len() != 8 {
            let first = get(g, "first");
            let name = if first.truthy() { first } else { get(g, "org") };
            return exit(format!(
                "influenza genome {} does not have 8 segments",
                py_repr(name)
            ));
        }
        for sg in segs {
            let acc = match sg {
                J::Obj(_) => get(sg, "accession").clone(),
                o => o.clone(),
            };
            match acc {
                J::Str(t) => flu_accs.push(t),
                o => return Err(format!("unsupported accession {}", py_repr(&o)).into()),
            }
        }
    }
    let (q, o) = (py_str(query), py_str(og));
    let mut all = vec![q.clone(), o.clone()];
    all.extend(cov_accs.iter().cloned());
    all.extend(flu_accs.iter().cloned());
    if !uniq(&all) {
        return exit(s(
            "selection accessions are not unique across query, S_cov, S_flu, and outgroup",
        ));
    }
    let fl: HashSet<&String> = flu_accs.iter().collect();
    if pin_cov.iter().any(|c| fl.contains(c)) || fl.contains(&q) || fl.contains(&o) {
        return exit(s("S_flu membership overlaps query, S_cov, or the outgroup"));
    }
    Ok(())
}

#[derive(Clone)]
pub struct G {
    pub org: String,
    pub segs: Vec<String>,
    pub header: String,
}

fn seg_no(v: &J) -> F<i64> {
    match v {
        J::Int(i) => Ok(*i),
        J::Float(f) => Ok(f.trunc() as i64),
        J::Bool(b) => Ok(*b as i64),
        J::Str(t) => t.trim_matches(py_space).parse().map_err(|_| {
            Fail::Fatal(format!(
                "ValueError: invalid literal for int() with base 10: {}",
                str_repr(t)
            ))
        }),
        o => Err(Fail::Fatal(format!(
            "TypeError: int() argument: {}",
            py_repr(o)
        ))),
    }
}

fn as_string(v: &J) -> F<String> {
    match v {
        J::Str(t) => Ok(t.clone()),
        o => Err(Fail::Fatal(format!("unsupported value {}", py_repr(o)))),
    }
}

/// `build_genomes()`: (query, flu, cov, outgroup).
pub fn build_genomes(sel: &J) -> F<(G, Vec<G>, Vec<G>, G)> {
    let qa = as_string(key(sel, "query")?)?;
    let oa = as_string(key(sel, "outgroup")?)?;
    let unseg = |org: &str, acc: &str| G {
        org: s(org),
        segs: vec![s(acc)],
        header: s(acc),
    };
    let mut flu = Vec::new();
    for k in ["flu_a", "flu_b"] {
        for g in key(sel, k)?.as_list().ok_or("TypeError: flu list")? {
            let org = as_string(key(g, "org")?)?;
            let mut segs: Vec<(i64, String)> = Vec::new();
            for sg in key(g, "segs")?.as_list().ok_or("TypeError: segs")? {
                segs.push((
                    seg_no(key(sg, "segment")?)?,
                    as_string(key(sg, "accession")?)?,
                ));
            }
            segs.sort_by_key(|x| x.0);
            let header = segs
                .first()
                .ok_or("IndexError: list index out of range")?
                .1
                .clone();
            flu.push(G {
                org,
                segs: segs.into_iter().map(|x| x.1).collect(),
                header,
            });
        }
    }
    let cov = match key(sel, "cov")? {
        J::Obj(kv) => kv
            .iter()
            .map(|(l, a)| Ok(unseg(l, &as_string(a)?)))
            .collect::<F<Vec<_>>>()?,
        J::List(_) => return Err("AttributeError: 'list' object has no attribute 'items'".into()),
        o => return Err(format!("AttributeError: {} has no attribute 'items'", py_repr(o)).into()),
    };
    Ok((unseg("Q", &qa), flu, cov, unseg("outgroup", &oa)))
}

/// `load_seqs()`: sequences from the hashed combined FASTA; by-accession copies must agree.
pub fn load_seqs(root: &Path, needed: &[String], combined: &Path) -> F<HashMap<String, String>> {
    let mut seqs = HashMap::new();
    for (h, q) in read_fa(combined)? {
        let acc = h
            .split(py_space)
            .find(|t| !t.is_empty())
            .ok_or("IndexError: list index out of range")?
            .to_string();
        if seqs.contains_key(&acc) {
            return exit(format!(
                "duplicate accession {acc} in {}",
                combined.display()
            ));
        }
        seqs.insert(acc, q);
    }
    let by_dir = root.join("data/raw/test-01/fasta/by-accession");
    if by_dir.is_dir() {
        let mut paths: Vec<PathBuf> = io(fs::read_dir(&by_dir), &by_dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                let n = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                n.len() > ".fasta".len() && n.ends_with(".fasta")
            })
            .collect();
        paths.sort();
        for p in paths {
            let recs = read_fa(&p)?;
            if recs.len() != 1 {
                return exit(format!("expected one record in {}", p.display()));
            }
            let acc = recs[0]
                .0
                .split(py_space)
                .find(|t| !t.is_empty())
                .unwrap_or("")
                .to_string();
            if let Some(have) = seqs.get(&acc) {
                if *have != recs[0].1 {
                    return exit(format!(
                        "by-accession {} differs from hashed combined FASTA",
                        p.display()
                    ));
                }
            }
        }
    }
    let missing: Vec<String> = needed
        .iter()
        .filter(|a| !seqs.contains_key(*a))
        .cloned()
        .collect();
    if !missing.is_empty() {
        return exit(format!("missing FASTA: {}", list_repr(&missing)));
    }
    Ok(seqs)
}

fn require_tool_versions(mafft: &str, iqtree: &str, pins: &J, log: &mut Log, cwd: &Path) -> F<()> {
    let tools = key(pins, "tools")?;
    let want_m = py_str(key(tools, "mafft")?);
    let want_i = py_str(key(tools, "iqtree")?);
    let m = run(&[s(mafft), s("--version")], cwd, log)?;
    let i = run(&[s(iqtree), s("--version")], cwd, log)?;
    let mt = format!("{}{}", m.stdout, m.stderr);
    let it = format!("{}{}", i.stdout, i.stderr);
    if !mt.contains(&want_m) {
        return exit(format!(
            "MAFFT version mismatch: wanted {want_m}, got {}",
            str_repr(mt.trim_matches(py_space))
        ));
    }
    if !it.contains(&want_i) {
        return exit(format!(
            "IQ-TREE version mismatch: wanted {want_i}, got {}",
            str_repr(it.trim_matches(py_space))
        ));
    }
    log.w(&format!(
        "# tool versions ok: MAFFT {want_m}, IQ-TREE {want_i}\n"
    ))
}

fn concat(g: &G, seqs: &HashMap<String, String>, spacer: &str) -> String {
    g.segs
        .iter()
        .map(|a| seqs[a].as_str())
        .collect::<Vec<_>>()
        .join(spacer)
}

/// `filter_alignment()`: drop columns with gap fraction > 0.50; None when lengths differ.
fn filter_alignment(aln: &[(String, String)]) -> (Option<Vec<(String, String)>>, usize, usize) {
    let rows: Vec<Vec<char>> = aln.iter().map(|(_, q)| q.chars().collect()).collect();
    let lens: BTreeSet<usize> = rows.iter().map(Vec::len).collect();
    if lens.len() != 1 {
        return (None, 0, 0);
    }
    let alen = *lens.iter().next().unwrap();
    let n = rows.len() as f64;
    let keep: Vec<usize> = (0..alen)
        .filter(|&i| (rows.iter().filter(|r| r[i] == '-').count() as f64) / n <= GAP_FRACTION)
        .collect();
    let out = aln
        .iter()
        .zip(&rows)
        .map(|((h, _), r)| (h.clone(), keep.iter().map(|&i| r[i]).collect()))
        .collect();
    (Some(out), alen, keep.len())
}

/// `run_identity_gate()`, with the gate run in-process (Rust `covid-pairwise-identity`).
fn identity_gate(aln: &Path, log: &mut Log) -> F<(Option<f64>, Option<i64>, String)> {
    let cwd = aln.parent().unwrap_or(Path::new("."));
    log.w(&format!(
        "$ covid-pairwise-identity {}\n# cwd={}\n",
        aln.display(),
        cwd.display()
    ))?;
    let text = io(fs::read_to_string(aln), aln)?;
    let (so, se, rc) = match covid_pairwise_identity::mean_identity(&text) {
        Ok(covid_pairwise_identity::Outcome::Mean(l)) => (format!("{l}\n"), String::new(), 0),
        Ok(covid_pairwise_identity::Outcome::NoPairs(l)) => (format!("{l}\n"), String::new(), 2),
        Err(m) => (String::new(), format!("{m}\n"), 1),
    };
    log.w(&so)?;
    log.w(&se)?;
    log.w(&format!("# exit={rc}\n"))?;
    if rc != 0 {
        return exit(format!(
            "command failed ({rc}): covid-pairwise-identity {}\n{se}",
            aln.display()
        ));
    }
    let (mut mean, mut pairs) = (None, None);
    for tok in so.split(py_space).filter(|t| !t.is_empty()) {
        if let Some(v) = tok.strip_prefix("MEAN_PAIRWISE_IDENTITY=") {
            if v != "NA" {
                mean = Some(v.parse::<f64>().map_err(|_| {
                    format!(
                        "ValueError: could not convert string to float: {}",
                        str_repr(v)
                    )
                })?);
            }
        }
        if let Some(v) = tok.strip_prefix("PAIRS=") {
            pairs = Some(v.parse::<i64>().map_err(|_| {
                format!(
                    "ValueError: invalid literal for int() with base 10: {}",
                    str_repr(v)
                )
            })?);
        }
    }
    Ok((mean, pairs, s(so.trim_matches(py_space))))
}

pub struct Tools {
    pub mafft: String,
    pub iqtree: String,
}

type Obj = Vec<(String, J)>;
/// (jaccard, D_J, D_M); D_M None is "undefined".
type Pair = (Option<f64>, Option<f64>, Option<f64>);

fn notes_push(r: &mut Obj, n: String) {
    if let Some((_, J::List(l))) = r.iter_mut().find(|(k, _)| k == "notes") {
        l.push(J::Str(n));
    }
}

fn run_mafft_iqtree(
    in_fa: &Path,
    work: &Path,
    outgroup: &str,
    tools: &Tools,
    prefix: &str,
    log: &mut Log,
) -> F<Obj> {
    let mut r: Obj = vec![
        (s("status"), J::Str(s("INCONCLUSIVE"))),
        (s("sub"), J::Null),
        (s("notes"), J::List(vec![])),
    ];
    match inner(in_fa, work, outgroup, tools, prefix, log, &mut r) {
        Ok(()) => Ok(r),
        Err(Fail::Exit(m)) => {
            put(&mut r, "sub", J::Str(s("C-alignment")));
            notes_push(&mut r, format!("MAFFT or IQ-TREE failed: {m}"));
            Ok(r)
        }
        Err(e) => Err(e),
    }
}

fn inner(
    in_fa: &Path,
    work: &Path,
    outgroup: &str,
    tools: &Tools,
    prefix: &str,
    log: &mut Log,
    r: &mut Obj,
) -> F<()> {
    let p = run(
        &[
            s(&tools.mafft),
            s("--auto"),
            s("--maxiterate"),
            s("1000"),
            s("--thread"),
            s("1"),
            in_fa.display().to_string(),
        ],
        work,
        log,
    )?;
    let aln_fa = work.join(format!("{prefix}.aln.fa"));
    io(fs::write(&aln_fa, &p.stdout), &aln_fa)?;
    let aln = read_fa(&aln_fa)?;
    let calign = |r: &mut Obj, note: String| {
        put(r, "sub", J::Str(s("C-alignment")));
        notes_push(r, note);
    };
    if aln.is_empty() {
        calign(r, s("MAFFT produced an empty alignment"));
        return Ok(());
    }
    let (filtered, alen, ncols) = filter_alignment(&aln);
    put(r, "aligned_columns", J::Int(alen as i64));
    put(r, "filtered_columns", J::Int(ncols as i64));
    notes_push(r, format!("Column filter: {alen} aligned columns, {ncols} remaining after dropping gap fraction > 0.50."));
    let filtered = match filtered {
        Some(f) if ncols >= MIN_COLUMNS => f,
        _ => {
            calign(
                r,
                format!("Fewer than {MIN_COLUMNS} columns remain or lengths differ"),
            );
            return Ok(());
        }
    };
    let aln_filtered = work.join(format!("{prefix}.aln.filtered.fa"));
    write_fa(&aln_filtered, &filtered)?;
    let (mean, pairs, txt) = identity_gate(&aln_filtered, log)?;
    put(
        r,
        "mean_pairwise_identity",
        mean.map(J::Float).unwrap_or(J::Null),
    );
    put(r, "identity_pairs", pairs.map(J::Int).unwrap_or(J::Null));
    notes_push(r, format!("Identity gate output: {txt}"));
    if mean.is_none_or(|m| m < MIN_IDENTITY) {
        let m = mean.map(float_repr).unwrap_or(s("None"));
        calign(r, format!("Mean pairwise identity {m} is below 30% or NA"));
        return Ok(());
    }
    let iq = work.join(format!("{prefix}-iqtree"));
    if iq.exists() {
        io(fs::remove_dir_all(&iq), &iq)?;
    }
    io(fs::create_dir(&iq), &iq)?;
    let copy = iq.join("aln.filtered.fa");
    io(fs::copy(&aln_filtered, &copy), &copy)?;
    run(
        &[
            s(&tools.iqtree),
            s("-s"),
            copy.display().to_string(),
            s("-m"),
            s("MFP"),
            s("--ufboot"),
            s("1000"),
            s("--alrt"),
            s("1000"),
            s("--seed"),
            s(SEED),
            s("-T"),
            s(THREADS),
            s("-o"),
            s(outgroup),
            s("-pre"),
            s(prefix),
        ],
        &iq,
        log,
    )?;
    let tf = iq.join(format!("{prefix}.treefile"));
    let rep = iq.join(format!("{prefix}.iqtree"));
    if !tf.exists() || !rep.exists() {
        calign(
            r,
            s("IQ-TREE did not write the expected treefile or report"),
        );
        return Ok(());
    }
    put(r, "status", J::Str(s("tree")));
    put(r, "treefile", J::Str(tf.display().to_string()));
    put(r, "iqtree_report", J::Str(rep.display().to_string()));
    let nwk = io(fs::read_to_string(&tf), &tf)?;
    put(r, "newick", J::Str(s(nwk.trim_matches(py_space))));
    put(
        r,
        "iqtree_report_text",
        J::Str(io(fs::read_to_string(&rep), &rep)?),
    );
    Ok(())
}

struct Ctx<'a> {
    query: &'a G,
    flu: &'a [G],
    cov: &'a [G],
    og: &'a G,
    seqs: &'a HashMap<String, String>,
    tools: &'a Tools,
}

fn t_protocol(c: &Ctx, blast: &[(&str, Vec<Row>)], work: &Path, log: &mut Log) -> F<Obj> {
    let ev = PROTOCOL_EVALUE;
    let mut keep: HashMap<String, Vec<(i64, i64)>> = HashMap::new();
    for (_, rows) in blast {
        for r in rows {
            if r.evalue <= ev {
                keep.entry(c.query.header.clone())
                    .or_default()
                    .push((r.qstart, r.qend));
            }
        }
    }
    let mut refs: HashSet<String> = HashSet::new();
    for g in c.flu.iter().chain(c.cov) {
        refs.extend(g.segs.iter().cloned());
    }
    refs.insert(c.og.header.clone());
    for (_, rows) in blast {
        for r in rows {
            if r.evalue <= ev && refs.contains(&r.sacc) {
                let (a, b) = if r.sstart > r.send {
                    (r.send, r.sstart)
                } else {
                    (r.sstart, r.send)
                };
                keep.entry(r.sacc.clone()).or_default().push((a, b));
            }
        }
    }
    let empty = Vec::new();
    let mut required: Vec<(&str, &G)> = vec![("Q", c.query)];
    required.extend(c.flu.iter().map(|g| ("S_flu", g)));
    required.extend(c.cov.iter().map(|g| ("S_cov", g)));
    required.push(("outgroup", c.og));
    let (mut recs, mut zero, mut info) = (Vec::new(), Vec::new(), Vec::new());
    for (kind, g) in required {
        let mut kept = 0i64;
        let mut parts = Vec::new();
        for acc in &g.segs {
            let iv = keep.get(acc).unwrap_or(&empty);
            kept += covered_bases(&merge_intervals(iv));
            parts.push(extract_trimmed(&c.seqs[acc], iv));
        }
        let trimmed = parts.join(SPACER);
        let base = |extra: Vec<(String, J)>| {
            let mut o = vec![
                (s("kind"), J::Str(s(kind))),
                (s("org"), J::Str(g.org.clone())),
                (s("header"), J::Str(g.header.clone())),
            ];
            o.extend(extra);
            J::Obj(o)
        };
        info.push(base(vec![
            (s("kept_bases"), J::Int(kept)),
            (s("trimmed_len"), J::Int(trimmed.chars().count() as i64)),
        ]));
        if kept == 0 {
            zero.push((kind, g.org.clone(), g.header.clone(), base(vec![])));
        }
        recs.push((g.header.clone(), trimmed));
    }
    let payload = J::Obj(vec![
        (
            s("intervals_note"),
            J::Str(s("kept bases exclude N spacers")),
        ),
        (
            s("zero"),
            J::List(zero.iter().map(|z| z.3.clone()).collect()),
        ),
        (s("genomes"), J::List(info)),
    ]);
    let ti = work.join("TRIM-INFO.json");
    io(fs::write(&ti, dumps(&payload) + "\n"), &ti)?;
    if !zero.is_empty() {
        let list: Vec<String> = zero
            .iter()
            .map(|z| format!("{}:{}:{}", z.0, z.1, z.2))
            .collect();
        return Ok(vec![
            (s("status"), J::Str(s("INCONCLUSIVE"))),
            (s("sub"), J::Str(s("C-homology"))),
            (
                s("notes"),
                J::List(vec![J::Str(format!(
                    "Site-homology trim left zero kept bases in at least one required genome; MAFFT and IQ-TREE were not run (C-homology). Zero genomes: {}",
                    list.join(", ")
                ))]),
            ),
            (s("trim"), payload),
        ]);
    }
    let in_fa = work.join("combined.trimmed.fa");
    write_fa(&in_fa, &recs)?;
    let mut t = run_mafft_iqtree(&in_fa, work, &c.og.header, c.tools, "t-protocol", log)?;
    put(&mut t, "trim", payload);
    Ok(t)
}

fn t_full(c: &Ctx, work: &Path, log: &mut Log) -> F<Obj> {
    let mut recs = Vec::new();
    for g in std::iter::once(c.query)
        .chain(c.flu)
        .chain(c.cov)
        .chain(std::iter::once(c.og))
    {
        recs.push((g.header.clone(), concat(g, c.seqs, SPACER)));
    }
    let in_fa = work.join("combined.full.fa");
    write_fa(&in_fa, &recs)?;
    run_mafft_iqtree(&in_fa, work, &c.og.header, c.tools, "t-full", log)
}

fn of(x: Option<f64>) -> J {
    x.map(J::Float).unwrap_or(J::Null)
}
fn dm_j(x: Option<f64>) -> J {
    x.map(J::Float).unwrap_or(J::Str(s("undefined")))
}

/// Method 3 result object, with "pairs" kept separate.
pub struct M3 {
    pub obj: Obj,
    pub pairs: J,
}

pub fn method3(query: &G, flu: &[G], cov: &[G], og: &G, seqs: &HashMap<String, String>) -> F<M3> {
    let genomes: Vec<&G> = std::iter::once(query)
        .chain(cov)
        .chain(flu)
        .chain(std::iter::once(og))
        .collect();
    let names: Vec<String> = genomes.iter().map(|g| g.header.clone()).collect();
    let mut kinds: HashMap<String, &str> = HashMap::new();
    kinds.insert(query.header.clone(), "Q");
    for g in cov {
        kinds.insert(g.header.clone(), "S_cov");
    }
    for g in flu {
        kinds.insert(g.header.clone(), "S_flu");
    }
    kinds.insert(og.header.clone(), "outgroup");
    let mut kmers = Vec::new();
    let mut sizes: Vec<(String, J)> = Vec::new();
    for g in &genomes {
        let km = canonical_kmers(&concat(g, seqs, ""), K);
        put(&mut sizes, &g.header, J::Int(km.len() as i64));
        kmers.push(km);
    }
    let n = names.len();
    // (jaccard, D_J, D_M) for each ordered pair; symmetric.
    let mut pr: HashMap<(usize, usize), Pair> = HashMap::new();
    let mut pair_keys: Vec<(String, (usize, usize))> = Vec::new();
    for i in 0..n {
        for j in 0..n {
            if i == j {
                continue;
            }
            let v = if let Some(v) = pr.get(&(j, i)) {
                *v
            } else {
                let jac = jaccard(&kmers[i], &kmers[j]);
                (jac, jac.map(|x| 1.0 - x), mash_distance(jac, K))
            };
            pr.insert((i, j), v);
            pair_keys.push((format!("{}|{}", names[i], names[j]), (i, j)));
        }
    }
    // Python keys "a|b" may collide for odd names; the later write wins, like the dict.
    let mut pairs_by_key: HashMap<String, (usize, usize)> = HashMap::new();
    for (k, ij) in &pair_keys {
        pairs_by_key.insert(k.clone(), *ij);
        let rev = format!("{}|{}", names[ij.1], names[ij.0]);
        pairs_by_key.insert(rev, (ij.1, ij.0));
    }
    let rec = |a: &str, b: &str| pr[&pairs_by_key[&format!("{a}|{b}")]];
    let finites: Vec<f64> = pairs_by_key.values().filter_map(|ij| pr[ij].2).collect();
    let large = finites
        .iter()
        .cloned()
        .reduce(f64::max)
        .map(|m| m + 1.0)
        .unwrap_or(1.0);
    let mut dm = vec![vec![0.0f64; n]; n];
    for i in 0..n {
        for j in 0..n {
            if i != j {
                let (_, dj, d) = rec(&names[i], &names[j]);
                dm[i][j] = d.unwrap_or(dj.unwrap_or(1.0));
            }
        }
    }
    let q = &query.header;
    let mut cov_ds = Vec::new();
    let mut flu_ds = Vec::new();
    let mut nearest: Option<J> = None;
    let mut nearest_kind = "";
    let mut nearest_d: Option<f64> = None;
    let mut ties: Vec<J> = Vec::new();
    for name in &names {
        if name == q {
            continue;
        }
        let (jac, dj, d) = rec(q, name);
        let used = d.unwrap_or(large);
        let kind = kinds[name];
        let entry = J::Obj(vec![
            (s("name"), J::Str(name.clone())),
            (s("kind"), J::Str(s(kind))),
            (s("D_M"), dm_j(d)),
            (s("D_J"), of(dj)),
            (s("jaccard"), of(jac)),
            (s("used"), J::Float(used)),
        ]);
        if kind == "S_cov" {
            cov_ds.push(used);
        } else if kind == "S_flu" {
            flu_ds.push(used);
        }
        // `if nearest_d is None or used < nearest_d - 1e-18: ... elif abs(used - nearest_d) <= 1e-18: ...`
        let better = nearest_d.is_none_or(|nd| used < nd - 1e-18);
        if better {
            nearest = Some(entry.clone());
            nearest_kind = kind;
            nearest_d = Some(used);
            ties = vec![entry];
        } else if nearest_d.is_some_and(|nd| (used - nd).abs() <= 1e-18) {
            ties.push(entry);
        }
    }
    let mean = |v: &[f64]| {
        if v.is_empty() {
            None
        } else {
            Some(py_sum(v.iter().cloned()) / v.len() as f64)
        }
    };
    let d_cov = mean(&cov_ds);
    let d_flu = mean(&flu_ds);
    let size0 = genomes.iter().zip(&kmers).any(|(_, k)| k.is_empty());
    let (primary, reason) = if cov_ds.is_empty() || flu_ds.is_empty() || size0 {
        ("INCONCLUSIVE", "empty k-mer set or missing comparison set")
    } else if ties.len() != 1 {
        ("INCONCLUSIVE", "tie for nearest reference")
    } else if nearest_kind == "outgroup" {
        ("INCONCLUSIVE", "nearest reference is the outgroup")
    } else if nearest_kind == "S_cov" && matches!((d_cov, d_flu), (Some(c), Some(f)) if c < f) {
        (
            "AGREE",
            "nearest reference is in S_cov and mean d_cov < d_flu",
        )
    } else if nearest_kind == "S_flu" || matches!((d_cov, d_flu), (Some(c), Some(f)) if f < c) {
        (
            "DISAGREE",
            "nearest reference is in S_flu or mean d_flu < d_cov",
        )
    } else {
        (
            "INCONCLUSIVE",
            "nearest/mean rule did not reach AGREE or DISAGREE",
        )
    };
    let nwk = neighbor_joining(&names, &dm);
    let (lv, parts) = parse_newick_bipartitions(&nwk)?;
    let leaves: BTreeSet<String> = lv.into_iter().collect();
    let parts: Vec<BTreeSet<String>> = parts
        .into_iter()
        .map(|(c, _)| c.into_iter().collect())
        .collect();
    let expected: BTreeSet<String> = names.iter().cloned().collect();
    let flu_h: BTreeSet<String> = flu.iter().map(|g| g.header.clone()).collect();
    let cov_h: BTreeSet<String> = cov.iter().map(|g| g.header.clone()).collect();
    let ogn = og.header.clone();
    let (topo, topo_reason) = if leaves != expected {
        ("INCONCLUSIVE", "NJ leaf set mismatch")
    } else {
        let other =
            |c: &BTreeSet<String>| -> BTreeSet<String> { leaves.difference(c).cloned().collect() };
        let og1: BTreeSet<String> = [ogn.clone()].into_iter().collect();
        let mut og_ok = parts.iter().any(|c| *c == og1 || other(c) == og1);
        let has = |a: &BTreeSet<String>, b: &BTreeSet<String>| {
            let u: BTreeSet<String> = a.union(b).cloned().collect();
            u == leaves && parts.iter().any(|c| c == a || other(c) == *a)
        };
        let with = |base: &BTreeSet<String>, x: &str| {
            let mut t = base.clone();
            t.insert(s(x));
            t
        };
        let has_b = has(&with(&cov_h, q), &with(&flu_h, &ogn));
        let has_a = has(&with(&flu_h, q), &with(&cov_h, &ogn));
        if !og_ok && (has_b || has_a) {
            og_ok = true;
        }
        if !og_ok {
            ("INCONCLUSIVE", "outgroup split absent in NJ tree")
        } else if has_b {
            ("AGREE", "NJ: Q groups with S_cov excluding S_flu")
        } else if has_a {
            ("DISAGREE", "NJ: Q groups with S_flu excluding S_cov")
        } else {
            ("DISAGREE", "NJ: Q groups with neither S_cov nor S_flu")
        }
    };
    let mut method = primary;
    let mut reason_s = s(reason);
    let decided = |x: &str| x == "AGREE" || x == "DISAGREE";
    if decided(primary) && decided(topo) && primary != topo {
        method = "INCONCLUSIVE";
        reason_s = format!("primary {primary} conflicts with NJ topology {topo}");
    }
    let mut pairs: Vec<(String, J)> = Vec::new();
    for (k, _) in &pair_keys {
        let (jac, dj, d) = pr[&pairs_by_key[k]];
        put(
            &mut pairs,
            k,
            J::Obj(vec![
                (s("jaccard"), of(jac)),
                (s("D_J"), of(dj)),
                (s("D_M"), dm_j(d)),
            ]),
        );
    }
    let obj = vec![
        (s("k"), J::Int(K as i64)),
        (s("kmer_sizes"), J::Obj(sizes)),
        (s("d_cov"), of(d_cov)),
        (s("d_flu"), of(d_flu)),
        (s("nearest"), nearest.unwrap_or(J::Null)),
        (s("ties"), J::List(ties)),
        (s("primary"), J::Str(s(primary))),
        // Python returns `"primary_reason": reason` after `reason` was overwritten by a conflict, so both
        // fields carry the conflict text then.
        (s("primary_reason"), J::Str(reason_s.clone())),
        (s("nj_newick"), J::Str(nwk)),
        (s("nj_topology"), J::Str(s(topo))),
        (s("nj_reason"), J::Str(s(topo_reason))),
        (s("verdict"), J::Str(s(method))),
        (s("reason"), J::Str(reason_s)),
    ];
    Ok(M3 {
        obj,
        pairs: J::Obj(pairs),
    })
}

/// `json.dumps(v, sort_keys=True)` ordering: keys sorted by code point at every level.
pub fn sort_keys(v: &J) -> J {
    match v {
        J::Obj(kv) => {
            let mut x: Vec<(String, J)> =
                kv.iter().map(|(k, v)| (k.clone(), sort_keys(v))).collect();
            x.sort_by(|a, b| a.0.cmp(&b.0));
            J::Obj(x)
        }
        J::List(l) => J::List(l.iter().map(sort_keys).collect()),
        o => o.clone(),
    }
}

fn dump_sorted(v: &J) -> String {
    dumps(&sort_keys(v)) + "\n"
}

fn without(o: &Obj, k: &str) -> J {
    J::Obj(o.iter().filter(|(a, _)| a != k).cloned().collect())
}

fn sget<'a>(o: &'a Obj, k: &str) -> Option<&'a J> {
    o.iter().find(|(a, _)| a == k).map(|(_, v)| v)
}

fn sub_or_notes(o: &Obj) -> String {
    match sget(o, "sub") {
        Some(J::Str(x)) if !x.is_empty() => x.clone(),
        _ => match sget(o, "notes") {
            Some(J::List(l)) => l.iter().map(py_str).collect::<Vec<_>>().join("; "),
            _ => String::new(),
        },
    }
}

/// Returns (stdout text, exit code). `Err` is a fatal error message (exit 1).
pub fn main_run(bindir: &Path) -> F<(String, i32)> {
    let root = PathBuf::from(std::env::var("Q17_ROOT").unwrap_or_else(|_| s(".")));
    let pins_p = root.join("tests").join("q17-pins.json");
    let pins = parse_json(&io(fs::read_to_string(&pins_p), &pins_p)?)?;
    let fa = key(&pins, "fasta")?;
    let fasta = root.join(as_string(key(fa, "path")?)?);
    let expected = as_string(key(fa, "sha256")?)?;
    let actual = sha256::hex(&io(fs::read(&fasta), &fasta)?);
    if actual.to_lowercase() != expected.to_lowercase() {
        return exit(format!(
            "FASTA hash mismatch: expected {expected} got {actual}"
        ));
    }
    let recs = read_fa(&fasta)?;
    let want_n = key(fa, "n_records")?;
    if J::Int(recs.len() as i64) != *want_n {
        return exit(format!(
            "FASTA record count {} != {}",
            recs.len(),
            py_str(want_n)
        ));
    }
    let sel_p = root.join("results").join("test-01").join("selection.json");
    let sel = parse_json(&io(fs::read_to_string(&sel_p), &sel_p)?)?;
    validate_selection(&sel, &pins)?;
    let (query, flu, cov, og) = build_genomes(&sel)?;
    let mut needed = vec![query.header.clone(), og.header.clone()];
    for g in flu.iter().chain(&cov).chain([&og, &query]) {
        needed.extend(g.segs.iter().cloned());
    }
    let seqs = load_seqs(&root, &needed, &fasta)?;

    let out = std::env::var("Q17_RESULT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| root.join("results").join("test-01").join("q17"));
    io(fs::create_dir_all(&out), &out)?;
    let work = out.join("work");
    io(fs::create_dir_all(&work), &work)?;
    let log_p = out.join("commands.log");
    let mut log = Log(io(
        OpenOptions::new().create(true).append(true).open(&log_p),
        &log_p,
    )?);
    log.w(&format!(
        "\n# Q-17 start {}\n# FASTA sha256={actual}\n",
        clock::now()
    ))?;
    // The Python runner copied tools/test01_mean_pairwise_identity.py here before running it; the Rust
    // runner uses the in-process covid-pairwise-identity port instead, so there is no script to copy.
    let tools = Tools {
        mafft: bindir.join("mafft").display().to_string(),
        iqtree: bindir.join("iqtree3").display().to_string(),
    };
    require_tool_versions(&tools.mafft, &tools.iqtree, &pins, &mut log, &out)?;

    let blast_dir = root.join("results").join("test-01").join("blast");
    let accs = |gs: &[G]| -> Vec<String> {
        let mut v: Vec<String> = gs
            .iter()
            .flat_map(|g| g.segs.iter().cloned())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        v.dedup();
        v
    };
    let mut blast: Vec<(&str, Vec<Row>)> = Vec::new();
    for (name, a) in [
        ("S_flu", accs(&flu)),
        ("S_cov", accs(&cov)),
        ("outgroup", vec![og.header.clone()]),
    ] {
        let p = blast_dir.join(format!("{}.{name}.tsv", query.header));
        let rows = parse_blast_tsv(&p).map_err(Fail::Exit)?;
        blast.push((name, resolve_blast_table(rows, &a)));
    }

    let ctx = Ctx {
        query: &query,
        flu: &flu,
        cov: &cov,
        og: &og,
        seqs: &seqs,
        tools: &tools,
    };
    let tp = work.join("t-protocol");
    io(fs::create_dir_all(&tp), &tp)?;
    let t1 = t_protocol(&ctx, &blast, &tp, &mut log)?;
    let mut m2: Obj = vec![
        (s("attempt"), J::Str(s("T-protocol"))),
        (s("raw"), without(&t1, "iqtree_report_text")),
    ];
    let mut tree_verdict = s("INCONCLUSIVE");
    let mut tree_reason = sub_or_notes(&t1);
    let fl_h: Vec<String> = flu.iter().map(|g| g.header.clone()).collect();
    let cv_h: Vec<String> = cov.iter().map(|g| g.header.clone()).collect();
    let score = |t: &Obj, m2: &mut Obj, v: &mut String, r: &mut String| -> F<()> {
        let nwk = sget(t, "newick").and_then(J::as_str).unwrap_or("");
        let sc = assess_tree(nwk, &query.header, &og.header, &fl_h, &cv_h)?;
        *v = py_str(sc.get("verdict").unwrap_or(&J::Null));
        *r = py_str(sc.get("reason").unwrap_or(&J::Null));
        put(m2, "assessment", sc);
        Ok(())
    };
    let is_tree = |t: &Obj| matches!(sget(t, "status"), Some(J::Str(x)) if x == "tree");
    if is_tree(&t1) {
        score(&t1, &mut m2, &mut tree_verdict, &mut tree_reason)?;
    } else {
        let t2d = work.join("t-full");
        io(fs::create_dir_all(&t2d), &t2d)?;
        let t2 = t_full(&ctx, &t2d, &mut log)?;
        put(&mut m2, "attempt", J::Str(s("T-full")));
        put(&mut m2, "t_protocol", without(&t1, "iqtree_report_text"));
        put(&mut m2, "raw", without(&t2, "iqtree_report_text"));
        if is_tree(&t2) {
            score(&t2, &mut m2, &mut tree_verdict, &mut tree_reason)?;
        } else {
            tree_verdict = s("INCONCLUSIVE");
            tree_reason = sub_or_notes(&t2);
            put(
                &mut m2,
                "notes",
                sget(&t2, "notes").cloned().unwrap_or(J::Null),
            );
        }
    }
    put(&mut m2, "verdict", J::Str(tree_verdict.clone()));
    put(&mut m2, "reason", J::Str(tree_reason.clone()));

    let m3 = method3(&query, &flu, &cov, &og, &seqs)?;
    let g3 = |k: &str| sget(&m3.obj, k).cloned().unwrap_or(J::Null);
    let m3v = py_str(&g3("verdict"));
    let overall = if tree_verdict == "DISAGREE" || m3v == "DISAGREE" {
        "FAIL"
    } else {
        "PASS"
    };
    let summary = J::Obj(vec![
        (s("written_at"), J::Str(clock::now())),
        (s("test1_letter_unchanged"), J::Str(s("B-blast"))),
        (s("fasta_sha256"), J::Str(actual.clone())),
        (s("method2_verdict"), J::Str(tree_verdict)),
        (s("method2_reason"), J::Str(tree_reason)),
        (
            s("method2_attempt"),
            sget(&m2, "attempt").cloned().unwrap_or(J::Null),
        ),
        (s("method3_verdict"), g3("verdict")),
        (s("method3_reason"), g3("reason")),
        (s("method3_primary"), g3("primary")),
        (s("method3_nj"), g3("nj_topology")),
        (s("d_cov"), g3("d_cov")),
        (s("d_flu"), g3("d_flu")),
        (s("nearest"), g3("nearest")),
        (s("q17_verification"), J::Str(s(overall))),
        (
            s("status"),
            J::Str(format!("Q-17 {overall} (letter remains B-blast)")),
        ),
    ]);
    let w = |name: &str, v: &J| -> F<()> {
        let p = out.join(name);
        io(fs::write(&p, dump_sorted(v)), &p)
    };
    w("SUMMARY.json", &summary)?;
    w("method2.json", &J::Obj(m2))?;
    w("method3.json", &J::Obj(m3.obj.clone()))?;
    w("method3-pairs.json", &m3.pairs)?;
    log.w(&format!(
        "# Q-17 end {} verification={overall}\n",
        clock::now()
    ))?;
    Ok((dump_sorted(&summary), if overall == "PASS" { 0 } else { 1 }))
}
