use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

const FASTA: &str = "/workspace/covid/data/raw/test-01/fasta/all-selected.fasta";
const BLAST: &str = "/workspace/covid/results/test-01/blast";
const GATE: &str = "/workspace/covid/tools/test01_mean_pairwise_identity.py";
const SHA256: &str = "787a51c247a3fa2195f75989a28783e6edbe3ff38c76117115a87349ababa0b3";
const SPACER: &str = "NNNNNNNNNN";

fn read_fasta(path: impl AsRef<Path>) -> io::Result<Vec<(String, String)>> {
    let mut records: Vec<(String, String)> = Vec::new();
    for line in fs::read_to_string(path)?.lines() {
        if let Some(header) = line.strip_prefix('>') {
            records.push((
                header.split_whitespace().next().unwrap().into(),
                String::new(),
            ));
        } else if !line.trim().is_empty() {
            records.last_mut().unwrap().1.push_str(line.trim());
        }
    }
    Ok(records)
}

fn write_fasta(path: impl AsRef<Path>, records: &[(String, String)]) -> io::Result<()> {
    let mut file = File::create(path)?;
    for (name, sequence) in records {
        writeln!(file, ">{name}")?;
        for chunk in sequence.as_bytes().chunks(80) {
            file.write_all(chunk)?;
            file.write_all(b"\n")?;
        }
    }
    Ok(())
}

fn keep_interval(mask: &mut [bool], a: &str, b: &str) {
    let a: usize = a.parse().unwrap();
    let b: usize = b.parse().unwrap();
    mask[a.min(b) - 1..a.max(b)].fill(true);
}

fn protocol(
    genomes: &[Vec<&str>],
    records: &HashMap<String, String>,
) -> io::Result<Option<Vec<(String, String)>>> {
    let mut masks: HashMap<_, _> = records
        .iter()
        .map(|(id, seq)| (id.as_str(), vec![false; seq.len()]))
        .collect();
    let query = genomes[0][0];
    for group in ["S_cov", "S_flu", "outgroup"] {
        for line in fs::read_to_string(format!("{BLAST}/{query}.{group}.tsv"))?.lines() {
            let fields: Vec<_> = line.split('\t').collect();
            assert_eq!(fields.len(), 14);
            assert_eq!(fields[0], query);
            if fields[5].parse::<f64>().unwrap() <= 1e-5 {
                let subject = fields[2]
                    .split('|')
                    .find(|id| masks.contains_key(id))
                    .unwrap();
                keep_interval(masks.get_mut(query).unwrap(), fields[8], fields[9]);
                keep_interval(masks.get_mut(subject).unwrap(), fields[10], fields[11]);
            }
        }
    }

    let mut counts = File::create("t-protocol/kept-bases.tsv")?;
    writeln!(counts, "genome\tkept_bases")?;
    let mut trimmed = Vec::new();
    let mut empty = false;
    for genome in genomes {
        let mut intervals = Vec::new();
        for segment in genome {
            let sequence = &records[*segment];
            let mask = &masks[*segment];
            let mut start = 0;
            while start < mask.len() {
                if !mask[start] {
                    start += 1;
                    continue;
                }
                let end = start + mask[start..].iter().take_while(|keep| **keep).count();
                intervals.push(&sequence[start..end]);
                start = end;
            }
        }
        let count: usize = intervals.iter().map(|interval| interval.len()).sum();
        writeln!(counts, "{}\t{count}", genome[0])?;
        empty |= count == 0;
        trimmed.push((genome[0].to_owned(), intervals.join(SPACER)));
    }
    Ok((!empty).then_some(trimmed))
}

fn low_priority(program: &str) -> Command {
    let mut command = Command::new("nice");
    command.args(["-n", "19", "ionice", "-c3", program]);
    command
}

fn attempt(dir: &str, sequences: &[(String, String)]) -> io::Result<bool> {
    let dir = Path::new(dir);
    write_fasta(dir.join("in.fa"), sequences)?;
    let mafft = low_priority("mafft")
        .args(["--auto", "--maxiterate", "1000", "--thread", "1", "in.fa"])
        .current_dir(dir)
        .stdout(File::create(dir.join("aln.fa"))?)
        .stderr(File::create(dir.join("mafft.stderr"))?)
        .status()?;
    if !mafft.success() {
        fs::write(dir.join("outcome.txt"), format!("MAFFT failed ({mafft})\n"))?;
        return Ok(false);
    }

    let mut alignment = read_fasta(dir.join("aln.fa"))?;
    let expected: HashSet<_> = sequences.iter().map(|(name, _)| name).collect();
    assert_eq!(alignment.len(), sequences.len());
    assert_eq!(expected, alignment.iter().map(|(name, _)| name).collect());
    let columns = alignment[0].1.len();
    assert!(alignment.iter().all(|(_, seq)| seq.len() == columns));
    let keep: Vec<_> = (0..columns)
        .map(|column| {
            let gaps = alignment
                .iter()
                .filter(|(_, seq)| seq.as_bytes()[column] == b'-')
                .count();
            gaps * 2 <= alignment.len()
        })
        .collect();
    let retained = keep.iter().filter(|&&retain| retain).count();
    fs::write(dir.join("columns.txt"), format!("{columns} {retained}\n"))?;
    for (_, seq) in &mut alignment {
        *seq = seq
            .chars()
            .zip(&keep)
            .filter_map(|(base, &keep)| keep.then_some(base))
            .collect();
    }
    write_fasta(dir.join("aln.filtered.fa"), &alignment)?;
    let gate = Command::new("/usr/bin/python3")
        .args([GATE, "aln.filtered.fa"])
        .current_dir(dir)
        .output()?;
    fs::write(dir.join("identity.txt"), &gate.stdout)?;
    fs::write(dir.join("identity.stderr"), &gate.stderr)?;
    let identity = String::from_utf8_lossy(&gate.stdout)
        .split_whitespace()
        .next()
        .and_then(|field| field.strip_prefix("MEAN_PAIRWISE_IDENTITY="))
        .and_then(|value| value.parse::<f64>().ok());
    if retained < 200 || !gate.status.success() || !identity.is_some_and(|value| value >= 0.30) {
        fs::write(dir.join("outcome.txt"), "INCONCLUSIVE (C-alignment)\n")?;
        return Ok(false);
    }

    let tree_dir = dir.join("iqtree");
    fs::create_dir(&tree_dir)?;
    let tree = low_priority("iqtree")
        .args([
            "-s",
            "../aln.filtered.fa",
            "-m",
            "MFP",
            "--ufboot",
            "1000",
            "--alrt",
            "1000",
            "--seed",
            "12345",
            "-T",
            "1",
            "-o",
            "NC_140766.1",
            "-pre",
            "tree",
        ])
        .current_dir(&tree_dir)
        .stdout(File::create(dir.join("iqtree.stdout"))?)
        .stderr(File::create(dir.join("iqtree.stderr"))?)
        .status()?;
    let report = fs::metadata(tree_dir.join("tree.iqtree")).is_ok_and(|meta| meta.len() > 0);
    fs::write(
        dir.join("outcome.txt"),
        format!("IQ-TREE {tree}; report present: {report}\n"),
    )?;
    Ok(report)
}

fn main() -> io::Result<()> {
    let checksum = Command::new("sha256sum").arg(FASTA).output()?;
    assert!(checksum.status.success());
    fs::write("fasta.sha256", &checksum.stdout)?;
    if String::from_utf8_lossy(&checksum.stdout)
        .split_whitespace()
        .next()
        != Some(SHA256)
    {
        return Err(io::Error::other(
            "Pinned FASTA SHA-256 mismatch; halted before scoring",
        ));
    }

    let manifest = fs::read_to_string("genomes.txt")?;
    let genomes: Vec<Vec<_>> = manifest
        .lines()
        .map(|line| line.split_whitespace().collect())
        .collect();
    let records: HashMap<_, _> = read_fasta(FASTA)?.into_iter().collect();
    let selected: HashSet<_> = genomes.iter().flatten().copied().collect();
    assert_eq!(genomes.len(), 15);
    assert_eq!(genomes.iter().map(Vec::len).sum::<usize>(), 64);
    assert_eq!(selected.len(), 64);
    assert_eq!(selected, records.keys().map(String::as_str).collect());

    fs::create_dir("t-protocol")?;
    if let Some(trimmed) = protocol(&genomes, &records)? {
        if attempt("t-protocol", &trimmed)? {
            return Ok(());
        }
    } else {
        fs::write("t-protocol/outcome.txt", "INCONCLUSIVE (C-homology)\n")?;
    }

    fs::create_dir("t-full")?;
    let full: Vec<_> = genomes
        .iter()
        .map(|genome| {
            let segments: Vec<_> = genome.iter().map(|id| records[*id].as_str()).collect();
            (genome[0].to_owned(), segments.join(SPACER))
        })
        .collect();
    attempt("t-full", &full)?;
    Ok(())
}
