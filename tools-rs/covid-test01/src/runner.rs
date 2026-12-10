//! `main()`, `run_combined()` and `apply_tree_rule()` of tools/test01_run.py.

use crate::core::*;
use crate::py::{dumps, float_repr, list_repr, opt_float, parse_json, py_bool, str_repr, J};
use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Log(File);
impl Log {
    fn w(&mut self, s: &str) -> R<()> {
        self.0.write_all(s.as_bytes()).map_err(|e| e.to_string())
    }
}

/// `subprocess.run(..., text=True)` output: universal newlines.
pub fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b)
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

pub struct Out {
    pub stdout: String,
    pub stderr: String,
    pub code: i32,
}

pub fn exec(full: &[String], cwd: &Path) -> R<Out> {
    let o = Command::new(&full[0])
        .args(&full[1..])
        .current_dir(cwd)
        .output()
        .map_err(|e| format!("FileNotFoundError: {}: {e}", full[0]))?;
    Ok(Out {
        stdout: text(&o.stdout),
        stderr: text(&o.stderr),
        code: o.status.code().unwrap_or(-1),
    })
}

/// `run()` of the Python script: nice 19 once, log argv, stdout, stderr, exit.
fn run(cmd: &[String], cwd: &Path, log: &mut Log) -> R<Out> {
    let full: Vec<String> = if cmd.first().map(String::as_str) == Some("nice") {
        cmd.to_vec()
    } else {
        ["nice", "-n", "19"]
            .iter()
            .map(|s| s.to_string())
            .chain(cmd.iter().cloned())
            .collect()
    };
    log.w(&format!("$ {}\n# cwd={}\n", full.join(" "), cwd.display()))?;
    let p = exec(&full, cwd)?;
    if !p.stdout.is_empty() {
        log.w(&p.stdout)?;
        if !p.stdout.ends_with('\n') {
            log.w("\n")?;
        }
    }
    if !p.stderr.is_empty() {
        log.w(&p.stderr)?;
        if !p.stderr.ends_with('\n') {
            log.w("\n")?;
        }
    }
    log.w(&format!("# exit={}\n", p.code))?;
    if p.code != 0 {
        return Err(format!(
            "command failed ({}): {}\n{}",
            p.code,
            cmd.join(" "),
            p.stderr
        ));
    }
    Ok(p)
}

fn s(x: &str) -> String {
    x.to_string()
}

fn key<'a>(j: &'a J, k: &str) -> R<&'a J> {
    j.get(k).ok_or_else(|| format!("KeyError: {}", str_repr(k)))
}

fn genome_from(j: &J) -> R<Genome> {
    let org = key(j, "org")?.as_str().unwrap_or("").to_string();
    let mut segs = Vec::new();
    for sj in key(j, "segs")?.as_list().ok_or("segs is not a list")? {
        segs.push(Seg {
            segment: key(sj, "segment")?.clone(),
            accession: key(sj, "accession")?
                .as_str()
                .ok_or("accession is not a string")?
                .to_string(),
            length: sj.get("length").and_then(J::as_i64).unwrap_or(0),
        });
    }
    let concat_header = segs
        .first()
        .map(|s| s.accession.clone())
        .ok_or("IndexError: list index out of range")?;
    Ok(Genome {
        org,
        segs,
        concat_header,
    })
}

fn unseg(org: &str, acc: &str) -> Genome {
    Genome {
        org: org.into(),
        segs: vec![Seg {
            segment: J::Int(1),
            accession: acc.into(),
            length: 0,
        }],
        concat_header: acc.into(),
    }
}

pub struct Paths {
    pub bindir: PathBuf,
}

pub fn main_run(argv: &[String], paths: &Paths) -> R<String> {
    let mut root = std::env::var("TEST01_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    if argv.len() >= 2 {
        root = PathBuf::from(&argv[1]);
    }
    let raw = root.join("data/raw/test-01");
    let results = root.join("results/test-01");
    let work = raw.join("work");
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let mut manifest = std::env::var("TEST01_SELECTION")
        .map(PathBuf::from)
        .unwrap_or_else(|_| results.join("selection.json"));
    if !argv.is_empty() {
        manifest = PathBuf::from(&argv[0]);
    }
    let sel = parse_json(
        &fs::read_to_string(&manifest).map_err(|e| format!("{}: {e}", manifest.display()))?,
    )?;
    let q = key(&sel, "query")?;
    let query_acc = match q.as_str() {
        Some(x) if !x.trim_matches(covid_pairwise_identity::py_space).is_empty() => x.to_string(),
        _ => return Err("Q must be a single accession.version string.".into()),
    };
    if sel.get("query_segs").is_some_and(J::truthy) {
        return Err("This runner does not implement segmented or multi-record Q (per-segment aggregation / C-mixed). Refusing to continue.".into());
    }
    let outgroup_acc = key(&sel, "outgroup")?
        .as_str()
        .ok_or("outgroup is not a string")?
        .to_string();
    let mut flu: Vec<Genome> = Vec::new();
    for part in ["flu_a", "flu_b"] {
        for g in key(&sel, part)?.as_list().ok_or("flu list")? {
            flu.push(genome_from(g)?);
        }
    }
    let J::Obj(cov_kv) = key(&sel, "cov")? else {
        return Err("AttributeError: cov".into());
    };
    let cov_accs: Vec<String> = cov_kv
        .iter()
        .map(|(_, v)| v.as_str().unwrap_or("").to_string())
        .collect();
    let mut cov: Vec<Genome> = cov_kv
        .iter()
        .map(|(k, v)| unseg(k, v.as_str().unwrap_or("")))
        .collect();
    let mut og = unseg("outgroup", &outgroup_acc);

    // Load sequences
    let mut seqs: std::collections::HashMap<String, String> = Default::default();
    let fdir = raw.join("fasta/by-accession");
    if let Ok(rd) = fs::read_dir(&fdir) {
        let mut ps: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
        ps.sort();
        for p in ps {
            if p.extension().and_then(|x| x.to_str()) != Some("fasta") {
                continue;
            }
            let recs = read_fa(&p)?;
            if recs.len() != 1 {
                return Err(format!("expected one record in {}", p.display()));
            }
            let acc = p.file_stem().unwrap().to_string_lossy().to_string();
            seqs.insert(acc, recs.into_iter().next().unwrap().1);
        }
    }
    let mut needed = vec![query_acc.clone(), outgroup_acc.clone()];
    needed.extend(cov_accs.iter().cloned());
    for g in &flu {
        needed.extend(g.segs.iter().map(|s| s.accession.clone()));
    }
    let missing: Vec<&String> = needed.iter().filter(|a| !seqs.contains_key(*a)).collect();
    if !missing.is_empty() {
        return Err(format!("missing FASTA: {}", list_repr(&missing)));
    }
    let clen = |a: &str| seqs[a].chars().count() as i64;
    for g in flu
        .iter_mut()
        .chain(cov.iter_mut())
        .chain(std::iter::once(&mut og))
    {
        for sg in g.segs.iter_mut() {
            sg.length = clen(&sg.accession);
        }
    }

    let q_fa = work.join("Q.fa");
    let sflu_fa = work.join("S_flu.fa");
    let scov_fa = work.join("S_cov.fa");
    let og_fa = work.join("outgroup.fa");
    write_fa(&q_fa, &[(query_acc.clone(), seqs[&query_acc].clone())])?;
    let fl: Vec<(String, String)> = flu
        .iter()
        .flat_map(|g| {
            g.segs
                .iter()
                .map(|s| (s.accession.clone(), seqs[&s.accession].clone()))
        })
        .collect();
    write_fa(&sflu_fa, &fl)?;
    let cl: Vec<(String, String)> = cov_accs
        .iter()
        .map(|a| (a.clone(), seqs[a].clone()))
        .collect();
    write_fa(&scov_fa, &cl)?;
    write_fa(
        &og_fa,
        &[(outgroup_acc.clone(), seqs[&outgroup_acc].clone())],
    )?;

    let blast_dir = results.join("blast");
    fs::create_dir_all(&blast_dir).map_err(|e| e.to_string())?;
    let cmdlog = results.join("run-logs").join("commands.log");
    fs::create_dir_all(cmdlog.parent().unwrap()).map_err(|e| e.to_string())?;
    let mut log = Log(OpenOptions::new()
        .create(true)
        .append(true)
        .open(&cmdlog)
        .map_err(|e| e.to_string())?);
    log.w("\n# BLAST/analysis commands start\n")?;

    let b = |n: &str| paths.bindir.join(n).display().to_string();
    let (makeblastdb, blastn, mafft, iqtree) =
        (b("makeblastdb"), b("blastn"), b("mafft"), b("iqtree3"));
    let db_dir = work.join("blast-db");
    if db_dir.exists() {
        fs::remove_dir_all(&db_dir).map_err(|e| e.to_string())?;
    }
    fs::create_dir(&db_dir).map_err(|e| e.to_string())?;
    for (name, fa) in [
        ("S_flu", &sflu_fa),
        ("S_cov", &scov_fa),
        ("outgroup", &og_fa),
    ] {
        let cmd = vec![
            makeblastdb.clone(),
            s("-in"),
            fa.display().to_string(),
            s("-dbtype"),
            s("nucl"),
            s("-parse_seqids"),
            s("-out"),
            s(name),
        ];
        run(&cmd, &db_dir, &mut log)?;
    }
    let mut tables: Vec<(&str, Vec<Row>)> = Vec::new();
    for name in ["S_flu", "S_cov", "outgroup"] {
        let out = blast_dir.join(format!("{query_acc}.{name}.tsv"));
        let cmd = vec![
            blastn.clone(), s("-task"), s("blastn"), s("-query"), q_fa.display().to_string(), s("-db"),
            db_dir.join(name).display().to_string(), s("-evalue"), s("1e-5"), s("-max_target_seqs"), s("1000"),
            s("-max_hsps"), s("20"), s("-outfmt"),
            s("6 qseqid sacc sseqid pident length evalue bitscore qcovs qstart qend sstart send qlen slen"),
            s("-out"), out.display().to_string(),
        ];
        run(&cmd, &work, &mut log)?;
        let raw_rows = parse_blast_tsv(&out)?;
        let accs = match name {
            "S_flu" => genome_accessions(&flu),
            "S_cov" => genome_accessions(&cov),
            _ => genome_accessions(std::slice::from_ref(&og)),
        };
        tables.push((name, resolve_blast_table(raw_rows, &accs)));
    }
    let t = |n: &str| {
        tables
            .iter()
            .find(|(k, _)| *k == n)
            .map(|(_, v)| v.as_slice())
            .unwrap()
    };
    let mut flu_hits: Vec<Hit> = flu
        .iter()
        .map(|g| genome_hit(&query_acc, t("S_flu"), g))
        .collect();
    let mut cov_hits: Vec<Hit> = cov
        .iter()
        .map(|g| genome_hit(&query_acc, t("S_cov"), g))
        .collect();
    let mut og_hits = vec![genome_hit(&query_acc, t("outgroup"), &og)];
    let qlen_fa = clen(&query_acc);
    for h in flu_hits
        .iter_mut()
        .chain(cov_hits.iter_mut())
        .chain(og_hits.iter_mut())
    {
        if h.qlen.is_none() {
            h.qlen = Some(qlen_fa);
        }
    }
    let (flu_best, flu_tie) = best_of_set(&flu_hits);
    let (cov_best, cov_tie) = best_of_set(&cov_hits);
    let q_has_flu = flu_hits.iter().any(|h| h.qualifying);
    let q_has_cov = cov_hits.iter().any(|h| h.qualifying);
    let q_has_og = og_hits.iter().any(|h| h.qualifying);
    let combined_allowed = q_has_flu && q_has_cov;
    let one_sided = (q_has_flu && !q_has_cov) || (q_has_cov && !q_has_flu);

    let mut notes: Vec<String> = Vec::new();
    let (letter, subcode): (String, Option<String>);
    if !q_has_flu && !q_has_cov {
        (letter, subcode) = (s("C"), Some(s("C-neither")));
        notes.push(s(
            "Query has no qualifying BLAST hit in either reference set.",
        ));
    } else if one_sided && q_has_flu && !q_has_cov {
        (letter, subcode) = (s("A-blast"), None);
        notes.push(s("Each query has a qualifying hit in S_flu and no qualifying hit in S_cov. Combined tree not built."));
    } else if one_sided && q_has_cov && !q_has_flu {
        (letter, subcode) = (s("B-blast"), None);
        notes.push(s("Each query has a qualifying hit in S_cov and no qualifying hit in S_flu. Combined tree not built."));
    } else {
        notes.push(s("Query has a qualifying hit in both S_flu and S_cov; combined alignment path is allowed."));
        if flu_tie || cov_tie {
            notes.push(s("A qualifying-bitscore tie is present; tree may still be built, but a bitscore bullet for A or B cannot pass if the compared best scores are tied."));
        }
        if !q_has_og {
            notes.push(s("Outgroup homology gate failed (no qualifying hit from Q to the outgroup). Tree monophyly tests cannot be used. A-blast/B-blast do not hold because both sets have qualifying hits."));
            (letter, subcode) = (s("C"), Some(s("C-unrooted")));
        } else {
            let ctx = Combined {
                query_acc: &query_acc,
                outgroup_acc: &outgroup_acc,
                seqs: &seqs,
                flu: &flu,
                cov: &cov,
                og: &og,
                tables: &tables,
                work: &work,
                results: &results,
                mafft: &mafft,
                iqtree: &iqtree,
                flu_best: &flu_best,
                cov_best: &cov_best,
                flu_tie,
                cov_tie,
            };
            let (l, sc) = run_combined(&ctx, &mut log, &mut notes)?;
            (letter, subcode) = (l, sc);
        }
    }
    let hits = |v: &[Hit]| J::List(v.iter().map(Hit::to_json).collect());
    let best = |b: &Option<Vec<Hit>>| b.as_ref().map_or(J::Null, |v| hits(v));
    let summary = J::Obj(vec![
        (s("query"), J::Str(query_acc.clone())),
        (s("outgroup"), J::Str(outgroup_acc.clone())),
        (s("S_flu_hits"), hits(&flu_hits)),
        (s("S_cov_hits"), hits(&cov_hits)),
        (s("outgroup_hits"), hits(&og_hits)),
        (s("q_has_qualifying_S_flu"), J::Bool(q_has_flu)),
        (s("q_has_qualifying_S_cov"), J::Bool(q_has_cov)),
        (s("q_has_qualifying_outgroup"), J::Bool(q_has_og)),
        (s("S_flu_best"), best(&flu_best)),
        (s("S_cov_best"), best(&cov_best)),
        (s("S_flu_best_tied"), J::Bool(flu_tie)),
        (s("S_cov_best_tied"), J::Bool(cov_tie)),
        (s("combined_alignment_allowed"), J::Bool(combined_allowed)),
        (s("one_sided"), J::Bool(one_sided)),
        (s("decision_letter"), J::Str(letter.clone())),
        (
            s("decision_subcode"),
            subcode.clone().map_or(J::Null, J::Str),
        ),
        (
            s("notes"),
            J::List(notes.iter().cloned().map(J::Str).collect()),
        ),
    ]);
    fs::write(results.join("BLAST-SUMMARY.json"), dumps(&summary)).map_err(|e| e.to_string())?;
    let mut out = format!("DECISION {letter}");
    if let Some(sc) = subcode.as_deref().filter(|x| !x.is_empty()) {
        out.push_str(&format!(" ({sc})"));
    }
    out.push('\n');
    out.push_str(&format!(
        "qualifying S_flu={} S_cov={} outgroup={}\n",
        py_bool(q_has_flu),
        py_bool(q_has_cov),
        py_bool(q_has_og)
    ));
    Ok(out)
}

struct Combined<'a> {
    query_acc: &'a str,
    outgroup_acc: &'a str,
    seqs: &'a std::collections::HashMap<String, String>,
    flu: &'a [Genome],
    cov: &'a [Genome],
    og: &'a Genome,
    tables: &'a [(&'a str, Vec<Row>)],
    work: &'a Path,
    results: &'a Path,
    mafft: &'a str,
    iqtree: &'a str,
    flu_best: &'a Option<Vec<Hit>>,
    cov_best: &'a Option<Vec<Hit>>,
    flu_tie: bool,
    cov_tie: bool,
}

fn run_combined(
    c: &Combined,
    log: &mut Log,
    notes: &mut Vec<String>,
) -> R<(String, Option<String>)> {
    let mut keep: Vec<(String, Vec<(i64, i64)>)> = Vec::new();
    fn push(keep: &mut Vec<(String, Vec<(i64, i64)>)>, k: &str, iv: (i64, i64)) {
        match keep.iter_mut().find(|(a, _)| a == k) {
            Some(e) => e.1.push(iv),
            None => keep.push((k.to_string(), vec![iv])),
        }
    }
    for (_, rows) in c.tables {
        for r in rows {
            if r.evalue <= PROTOCOL_EVALUE {
                push(&mut keep, c.query_acc, (r.qstart, r.qend));
            }
        }
    }
    let mut refs: BTreeSet<String> = BTreeSet::new();
    for g in c.flu.iter().chain(c.cov.iter()) {
        for sg in &g.segs {
            refs.insert(sg.accession.clone());
        }
    }
    refs.insert(c.outgroup_acc.to_string());
    for (_, rows) in c.tables {
        for r in rows {
            if r.evalue <= PROTOCOL_EVALUE && refs.contains(&r.sacc) {
                let (a, b) = if r.sstart > r.send {
                    (r.send, r.sstart)
                } else {
                    (r.sstart, r.send)
                };
                push(&mut keep, &r.sacc, (a, b));
            }
        }
    }
    let get = |acc: &str| {
        keep.iter()
            .find(|(a, _)| a == acc)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    let trimmed_of = |g: &Genome| -> (String, String, i64) {
        let mut kept = 0;
        let mut segs_out = Vec::new();
        for sg in &g.segs {
            let iv = get(&sg.accession);
            kept += covered_bases(&merge_intervals(&iv));
            segs_out.push(extract_trimmed(&c.seqs[&sg.accession], &iv));
        }
        (g.concat_header.clone(), segs_out.join(SPACER), kept)
    };
    let qg = Genome {
        org: "Q".into(),
        segs: vec![Seg {
            segment: J::Int(1),
            accession: c.query_acc.into(),
            length: 0,
        }],
        concat_header: c.query_acc.into(),
    };
    let mut required: Vec<(&str, &Genome)> = vec![("Q", &qg)];
    required.extend(c.flu.iter().map(|g| ("S_flu", g)));
    required.extend(c.cov.iter().map(|g| ("S_cov", g)));
    required.push(("outgroup", c.og));
    let mut recs = Vec::new();
    let mut zero = Vec::new();
    let mut info = Vec::new();
    for (kind, g) in &required {
        let (header, trimmed, kept) = trimmed_of(g);
        info.push(J::Obj(vec![
            (s("kind"), J::Str(kind.to_string())),
            (s("org"), J::Str(g.org.clone())),
            (s("header"), J::Str(header.clone())),
            (s("kept_bases"), J::Int(kept)),
            (s("trimmed_len"), J::Int(trimmed.chars().count() as i64)),
        ]));
        if kept == 0 {
            zero.push((kind.to_string(), g.org.clone(), header.clone()));
        }
        recs.push((header, trimmed));
    }
    let zj = J::List(
        zero.iter()
            .map(|(k, o, h)| {
                J::Obj(vec![
                    (s("kind"), J::Str(k.clone())),
                    (s("org"), J::Str(o.clone())),
                    (s("header"), J::Str(h.clone())),
                ])
            })
            .collect(),
    );
    let ti = J::Obj(vec![
        (
            s("intervals_note"),
            J::Str(s("kept bases exclude N spacers")),
        ),
        (s("zero"), zj),
        (s("genomes"), J::List(info)),
    ]);
    fs::write(c.results.join("TRIM-INFO.json"), dumps(&ti)).map_err(|e| e.to_string())?;
    if !zero.is_empty() {
        let z: Vec<String> = zero
            .iter()
            .map(|(k, o, h)| format!("{k}:{o}:{h}"))
            .collect();
        notes.push(format!(
            "Site-homology trim left zero kept bases in at least one required genome; MAFFT and IQ-TREE were not run (C-homology). Zero genomes: {}",
            z.join(", ")
        ));
        return Ok((s("C"), Some(s("C-homology"))));
    }
    let in_fa = c.work.join("combined.trimmed.fa");
    write_fa(&in_fa, &recs)?;
    let aln_fa = c.work.join("aln.fa");
    let full = vec![
        s("nice"),
        s("-n"),
        s("19"),
        c.mafft.to_string(),
        s("--auto"),
        s("--maxiterate"),
        s("1000"),
        s("--thread"),
        s("1"),
        in_fa.display().to_string(),
    ];
    let p = exec(&full, c.work)?;
    log.w(&format!(
        "$ {} --auto --maxiterate 1000 --thread 1 {}\n",
        c.mafft,
        in_fa.display()
    ))?;
    log.w(&p.stderr)?;
    log.w(&format!("# exit={}\n", p.code))?;
    if p.code != 0 {
        return Err(format!("mafft failed: {}", p.stderr));
    }
    fs::write(&aln_fa, &p.stdout).map_err(|e| e.to_string())?;

    let aln = read_fa(&aln_fa)?;
    if aln.is_empty() {
        notes.push(s("MAFFT produced an empty alignment."));
        return Ok((s("C"), Some(s("C-alignment"))));
    }
    let lens: BTreeSet<usize> = aln.iter().map(|(_, q)| q.chars().count()).collect();
    if lens.len() != 1 {
        notes.push(s("MAFFT alignment sequences have different lengths."));
        return Ok((s("C"), Some(s("C-alignment"))));
    }
    let alen = *lens.iter().next().unwrap();
    let cols: Vec<Vec<char>> = aln.iter().map(|(_, q)| q.chars().collect()).collect();
    let keep_cols: Vec<usize> = (0..alen)
        .filter(|&i| {
            (cols.iter().filter(|q| q[i] == '-').count() as f64 / aln.len() as f64) <= GAP_FRACTION
        })
        .collect();
    let filtered: Vec<(String, String)> = aln
        .iter()
        .zip(&cols)
        .map(|((n, _), q)| (n.clone(), keep_cols.iter().map(|&i| q[i]).collect()))
        .collect();
    let aln_filtered = c.work.join("aln.filtered.fa");
    write_fa(&aln_filtered, &filtered)?;
    let n_cols = keep_cols.len();
    notes.push(format!("Column filter: {alen} aligned columns, {n_cols} remaining after dropping gap fraction > 0.50."));
    if n_cols < MIN_COLUMNS {
        notes.push(format!(
            "Fewer than {MIN_COLUMNS} columns remain; alignment is not informative."
        ));
        return Ok((s("C"), Some(s("C-alignment"))));
    }

    // Identity gate: in-process Rust port of identity-gate-script.py (covid-pairwise-identity).
    let ident_out = c.work.join("identity-gate.txt");
    let atext = fs::read_to_string(&aln_filtered).map_err(|e| e.to_string())?;
    let (so, se, rc) = match covid_pairwise_identity::mean_identity(&atext) {
        Ok(covid_pairwise_identity::Outcome::Mean(l)) => (format!("{l}\n"), String::new(), 0),
        Ok(covid_pairwise_identity::Outcome::NoPairs(l)) => (format!("{l}\n"), String::new(), 2),
        Err(m) => (String::new(), format!("{m}\n"), 1),
    };
    log.w(&format!(
        "$ covid-pairwise-identity {}\n",
        aln_filtered.display()
    ))?;
    log.w(&so)?;
    log.w(&se)?;
    log.w(&format!("# exit={rc}\n"))?;
    fs::write(&ident_out, format!("{so}{se}")).map_err(|e| e.to_string())?;
    let strip = |x: &str| {
        x.trim_matches(covid_pairwise_identity::py_space)
            .to_string()
    };
    if rc != 0 {
        notes.push(format!(
            "Identity-gate script failed or reported no pairs: {} {}",
            strip(&so),
            strip(&se)
        ));
        return Ok((s("C"), Some(s("C-alignment"))));
    }
    let mut mean_id: Option<f64> = None;
    for tok in so
        .split(covid_pairwise_identity::py_space)
        .filter(|t| !t.is_empty())
    {
        if let Some(v) = tok.strip_prefix("MEAN_PAIRWISE_IDENTITY=") {
            if v != "NA" {
                mean_id = Some(v.parse().map_err(|_| {
                    format!(
                        "ValueError: could not convert string to float: {}",
                        str_repr(v)
                    )
                })?);
            }
        }
    }
    notes.push(format!("Identity gate output: {}", strip(&so)));
    if mean_id.is_none_or(|m| m < MIN_IDENTITY) {
        notes.push(format!(
            "Mean pairwise identity {} is below 30% or NA.",
            opt_float(mean_id)
        ));
        return Ok((s("C"), Some(s("C-alignment"))));
    }

    let iq_dir = c.results.join("iqtree-attempt-1");
    if iq_dir.exists() {
        return Err(format!(
            "IQ-TREE directory already exists: {}",
            iq_dir.display()
        ));
    }
    fs::create_dir(&iq_dir).map_err(|e| e.to_string())?;
    let aln_copy = iq_dir.join("aln.filtered.fa");
    fs::copy(&aln_filtered, &aln_copy).map_err(|e| e.to_string())?;
    let cmd = vec![
        c.iqtree.to_string(),
        s("-s"),
        aln_copy.display().to_string(),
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
        c.outgroup_acc.to_string(),
        s("-pre"),
        s("test01"),
    ];
    run(&cmd, &iq_dir, log)?;
    notes.push(format!(
        "IQ-TREE ran in {} with --seed {SEED} -T {THREADS} -o {}.",
        iq_dir.display(),
        c.outgroup_acc
    ));
    let treefile = iq_dir.join("test01.treefile");
    let report = iq_dir.join("test01.iqtree");
    if !treefile.exists() || !report.exists() {
        notes.push(s("IQ-TREE did not write the expected treefile or report."));
        return Ok((s("C"), Some(s("C-alignment"))));
    }
    let tree_text = strip(&fs::read_to_string(&treefile).map_err(|e| e.to_string())?);
    fs::write(
        c.results.join("iqtree-attempt-1-treefile-copy.nwk.txt"),
        format!("{tree_text}\n"),
    )
    .map_err(|e| e.to_string())?;
    let report_text = fs::read_to_string(&report).map_err(|e| e.to_string())?;
    let (d, sub, tn) = apply_tree_rule(&tree_text, &report_text, c)?;
    notes.extend(tn);
    Ok((d, sub))
}

type Set = BTreeSet<String>;

fn set_repr_sorted(v: &Set) -> String {
    list_repr(&v.iter().collect::<Vec<_>>())
}

fn apply_tree_rule(
    newick: &str,
    report_text: &str,
    c: &Combined,
) -> R<(String, Option<String>, Vec<String>)> {
    let mut notes = Vec::new();
    if report_text.contains("UNROOTED") {
        notes.push(s("IQ-TREE report contains the string UNROOTED (informational under a reversible model; not by itself C-unrooted)."));
    }
    let (leaf_list, parts_raw) = parse_newick_bipartitions(newick)?;
    let leaves: Set = leaf_list.into_iter().collect();
    let parts: Vec<(Set, String)> = parts_raw
        .into_iter()
        .map(|(cl, l)| (cl.into_iter().collect(), l))
        .collect();
    notes.push(format!(
        "Parsed {} leaves from the treefile: {}.",
        leaves.len(),
        leaves.iter().cloned().collect::<Vec<_>>().join(", ")
    ));
    let flu_h: Set = c.flu.iter().map(|g| g.concat_header.clone()).collect();
    let cov_h: Set = c.cov.iter().map(|g| g.concat_header.clone()).collect();
    let (q, og) = (c.query_acc.to_string(), c.outgroup_acc.to_string());
    let mut expected: Set = flu_h.union(&cov_h).cloned().collect();
    expected.insert(q.clone());
    expected.insert(og.clone());
    if leaves != expected {
        let missing: Set = expected.difference(&leaves).cloned().collect();
        let extra: Set = leaves.difference(&expected).cloned().collect();
        notes.push(format!(
            "Treefile leaf set does not exactly match the required taxa. missing={} extra={}",
            set_repr_sorted(&missing),
            set_repr_sorted(&extra)
        ));
        return Ok((s("C"), Some(s("C-alignment")), notes));
    }
    let minus = |a: &Set, b: &Set| -> Set { a.difference(b).cloned().collect() };
    let og_set: Set = [og.clone()].into_iter().collect();
    let mut og_ok = false;
    for (clade, label) in &parts {
        if *clade == og_set || minus(&leaves, clade) == og_set {
            og_ok = true;
            notes.push(format!(
                "Outgroup split found with label {}.",
                str_repr(label)
            ));
            break;
        }
    }
    if !og_ok {
        notes.push(s(
            "Outgroup does not form a single split from all other taxa.",
        ));
        return Ok((s("C"), Some(s("C-unrooted")), notes));
    }
    let support_for = |want: &Set, other: &Set| -> (Option<f64>, Option<f64>, Option<String>) {
        let u: Set = want.union(other).cloned().collect();
        if u != leaves {
            return (None, None, None);
        }
        for (clade, label) in &parts {
            if clade == want || minus(&leaves, clade) == *want {
                let (sh, uf) = parse_support_label(label);
                return (sh, uf, Some(label.clone()));
            }
        }
        (None, None, None)
    };
    let with = |a: &Set, x: &str| -> Set {
        let mut v = a.clone();
        v.insert(x.to_string());
        v
    };
    let (sh_a, uf_a, lab_a) = support_for(&with(&flu_h, &q), &with(&cov_h, &og));
    let (sh_b, uf_b, lab_b) = support_for(&with(&cov_h, &q), &with(&flu_h, &og));
    let opt_repr = |l: &Option<String>| l.as_ref().map_or_else(|| s("None"), |x| str_repr(x));
    let pass_support = |sh: Option<f64>,
                        uf: Option<f64>,
                        lab: &Option<String>,
                        name: &str,
                        notes: &mut Vec<String>|
     -> bool {
        notes.push(format!(
            "Critical branch {name}: label={} SH-aLRT={} UFBoot={}.",
            opt_repr(lab),
            opt_float(sh),
            opt_float(uf)
        ));
        let (Some(sh), Some(uf)) = (sh, uf) else {
            notes.push(format!(
                "Could not parse both SH-aLRT and UFBoot for {name}."
            ));
            return false;
        };
        let ok = uf >= UFBOOT_MIN && sh >= SHALRT_MIN;
        if !ok {
            notes.push(format!(
                "{name} support below thresholds (need UFBoot >= 95 and SH-aLRT >= 80)."
            ));
        }
        ok
    };
    let has_a = lab_a.is_some();
    let has_b = lab_b.is_some();
    notes.push(format!(
        "Bipartition {{Q \u{222a} S_flu}} | {{S_cov \u{222a} outgroup}} present={}.",
        py_bool(has_a)
    ));
    notes.push(format!(
        "Bipartition {{Q \u{222a} S_cov}} | {{S_flu \u{222a} outgroup}} present={}.",
        py_bool(has_b)
    ));
    let best_score = |b: &Option<Vec<Hit>>| {
        b.as_ref()
            .filter(|v| !v.is_empty())
            .and_then(|v| v[0].bitscore_max)
    };
    let flu_score = best_score(c.flu_best);
    let cov_score = best_score(c.cov_best);
    notes.push(format!(
        "Best qualifying bitscores: S_flu={} (tied={}), S_cov={} (tied={}).",
        opt_float(flu_score),
        py_bool(c.flu_tie),
        opt_float(cov_score),
        py_bool(c.cov_tie)
    ));
    let (a_bits, b_bits) = match (flu_score, cov_score) {
        (Some(f), Some(v)) => {
            if f == v {
                notes.push(s("Best qualifying bitscores are tied."));
            }
            (f > v, v > f)
        }
        _ => (false, false),
    };
    let a_tree = has_a && pass_support(sh_a, uf_a, &lab_a, "A", &mut notes);
    let b_tree = has_b && pass_support(sh_b, uf_b, &lab_b, "B", &mut notes);

    let nested_ok = |notes: &mut Vec<String>| -> bool {
        if flu_h.len() < 2 {
            notes.push(s(
                "A-nested cannot be reached: fewer than two S_flu genomes.",
            ));
            return false;
        }
        for (clade, label) in &parts {
            for side in [clade.clone(), minus(&leaves, clade)] {
                if !side.contains(&q) || side.contains(&og) {
                    continue;
                }
                let flu_in: Set = side.intersection(&flu_h).cloned().collect();
                if flu_in.is_empty() || flu_in == flu_h {
                    continue;
                }
                let (sh, uf) = parse_support_label(label);
                let (Some(sh), Some(uf)) = (sh, uf) else {
                    continue;
                };
                if uf >= UFBOOT_MIN && sh >= SHALRT_MIN {
                    notes.push(format!(
                        "A-nested candidate clade {} label={} SH-aLRT={} UFBoot={}.",
                        set_repr_sorted(&side),
                        str_repr(label),
                        float_repr(sh),
                        float_repr(uf)
                    ));
                    return true;
                }
            }
        }
        notes.push(s("No supported A-nested clade was found."));
        false
    };
    if a_tree && a_bits && !b_tree {
        if nested_ok(&mut notes) {
            return Ok((s("A-nested"), None, notes));
        }
        return Ok((s("A"), None, notes));
    }
    if b_tree && b_bits && !a_tree {
        return Ok((s("B"), None, notes));
    }
    // Same expression as the Python rule, kept literally for review.
    #[allow(clippy::nonminimal_bool)]
    let disagree = (a_tree && b_tree) || (a_tree && !a_bits) || (b_tree && !b_bits);
    if disagree {
        notes.push(s("Tree topology and BLAST bitscores disagree, or both A and B topologies were supported."));
        return Ok((s("C"), Some(s("C-BLAST")), notes));
    }
    if !a_tree && !b_tree {
        if !has_a && !has_b {
            notes.push(s("Supported rooted topology places Q with neither {{Q+S_flu}} nor {{Q+S_cov}}, or those splits are absent."));
            return Ok((s("C"), Some(s("C-neither")), notes));
        }
        return Ok((s("C"), Some(s("C-support")), notes));
    }
    Ok((s("C"), None, notes))
}
