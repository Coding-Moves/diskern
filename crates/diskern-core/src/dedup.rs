//! Duplicate detection: size-first staging, partial pre-hash filter, then parallel BLAKE3.
//!
//! 1. Group by size (collapsing hard-linked identities early) — unique sizes cannot be duplicates, skip them.
//! 2. Pre-hash a tiny 4 KiB head+tail sample for large same-size candidates (> 64 KiB) so multi-megabyte or multi-gigabyte files that differ in headers or footers never read their full payload from disk.
//! 3. Full-hash the remaining survivors in parallel (rayon + chunked streaming I/O), streaming live progress and checking cancellation mid-file.
//! 4. Group by hash — groups of 2+ distinct file identities are duplicate sets.

use crate::FileEntry;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Files larger than this get a fast 4 KiB head + 4 KiB tail pre-hash filter
/// before reading the entire file. Files at or below 64 KiB are hashed in a
/// single buffered read anyway, where opening twice would cost more than it saves.
const PREHASH_MIN_SIZE: u64 = 64 * 1024;
const PREHASH_SAMPLE_BYTES: usize = 4 * 1024;
/// Files at or above 256 KiB stream in 1 MiB chunks through `Hasher::update_rayon`
/// so multi-gigabyte ISOs saturate SIMD + idle Rayon workers without `mmap`
/// (`mmap` risks an uncatchable `SIGBUS` if another process truncates a live
/// file mid-scan) and observe cancellation within a single 1 MiB chunk.
const LARGE_HASH_MIN_SIZE: u64 = 256 * 1024;
const SMALL_HASH_BUF_BYTES: usize = 64 * 1024;
const LARGE_HASH_BUF_BYTES: usize = 1024 * 1024;

/// Live progress during duplicate candidate hashing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateProgress {
    pub candidates_hashed: u64,
    pub candidates_total: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateSet {
    pub hash: String,
    pub size: u64,
    pub paths: Vec<std::path::PathBuf>,
    /// Bytes reclaimable = size * (copies - 1).
    pub wasted: u64,
}

/// Find duplicate sets. Mutates entries in-place to record computed hashes.
pub fn find_duplicates(entries: &mut [FileEntry]) -> Vec<DuplicateSet> {
    static NEVER: AtomicBool = AtomicBool::new(false);
    find_duplicates_cancellable(entries, &NEVER)
        .expect("a run that cannot be cancelled cannot stop early")
}

/// [`find_duplicates`], abandoned as soon as `cancelled` is set. `None` means
/// it stopped early and the result is incomplete.
///
/// Hashing is where a scan of a real disk spends most of its time, so a
/// cancellation that can't reach stage 2 isn't a cancellation — the walk
/// finishing just means the user waits for the expensive half with no way
/// out.
pub fn find_duplicates_cancellable(
    entries: &mut [FileEntry],
    cancelled: &AtomicBool,
) -> Option<Vec<DuplicateSet>> {
    find_duplicates_filtered(entries, |_, _| true, cancelled)
}

/// [`find_duplicates_cancellable`], restricted to the entries `eligible`
/// accepts.
///
/// Duplicate sets are an *offer*: "you are storing this three times, keep
/// one". An entry the user is never allowed to act on doesn't belong in
/// that offer, and hashing it is work spent to produce a number nobody can
/// use. `eligible` is where the caller says which entries those are; it is
/// called exactly once per entry, before any hashing.
///
/// The index comes along because the interesting callers have already
/// worked something out per entry — `report` classifies first — and
/// looking that answer up by position beats re-deriving it or keeping a
/// set of paths the size of the disk.
pub fn find_duplicates_filtered<F>(
    entries: &mut [FileEntry],
    eligible: F,
    cancelled: &AtomicBool,
) -> Option<Vec<DuplicateSet>>
where
    F: Fn(usize, &FileEntry) -> bool,
{
    find_duplicates_filtered_with_progress(entries, eligible, cancelled, |_| {})
}

/// [`find_duplicates_filtered`] with live candidate hashing progress.
pub fn find_duplicates_filtered_with_progress<F, P>(
    entries: &mut [FileEntry],
    eligible: F,
    cancelled: &AtomicBool,
    on_progress: P,
) -> Option<Vec<DuplicateSet>>
where
    F: Fn(usize, &FileEntry) -> bool,
    P: Fn(DuplicateProgress) + Sync,
{
    for entry in entries.iter_mut() {
        entry.hash = None;
    }
    let keep: Vec<bool> = entries
        .iter()
        .enumerate()
        .map(|(i, e)| eligible(i, e))
        .collect();

    // Stage 1: bucket by size, keeping one canonical representative (smallest
    // path) per hard-link FileIdentity. Two hard-linked names share the same
    // underlying inode and can never form a duplicate set on their own, so
    // hashing both wastes I/O; choosing the lexicographically smallest path
    // keeps output deterministic even when the parallel directory walk is unsorted.
    let mut identity_groups: HashMap<crate::FileIdentity, (usize, Vec<usize>)> = HashMap::new();
    let mut unidentifiable: Vec<usize> = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        if !keep[i] {
            continue;
        }
        if let Some(id) = e.identity {
            match identity_groups.entry(id) {
                std::collections::hash_map::Entry::Vacant(slot) => {
                    slot.insert((i, Vec::new()));
                }
                std::collections::hash_map::Entry::Occupied(mut slot) => {
                    let (rep, aliases) = slot.get_mut();
                    if e.path < entries[*rep].path {
                        let prev_rep = *rep;
                        *rep = i;
                        aliases.push(prev_rep);
                    } else {
                        aliases.push(i);
                    }
                }
            }
        } else {
            unidentifiable.push(i);
        }
    }

    let mut by_size: HashMap<u64, Vec<usize>> = HashMap::new();
    for i in unidentifiable {
        by_size.entry(entries[i].size).or_default().push(i);
    }
    let mut aliases_by_rep: HashMap<usize, Vec<usize>> = HashMap::new();
    for (_id, (rep, aliases)) in identity_groups {
        by_size.entry(entries[rep].size).or_default().push(rep);
        if !aliases.is_empty() {
            aliases_by_rep.insert(rep, aliases);
        }
    }

    let mut small_candidates: Vec<usize> = Vec::new();
    let mut large_candidates: Vec<usize> = Vec::new();
    for (size, group) in by_size {
        if group.len() <= 1 {
            continue;
        }
        if size > PREHASH_MIN_SIZE {
            large_candidates.extend(group);
        } else {
            small_candidates.extend(group);
        }
    }

    // Stage 1.5: fast head+tail pre-hash for large same-size candidates (> 64 KiB).
    // Two large files with different first/last 4 KiB blocks cannot have the
    // same full BLAKE3 digest, avoiding full disk reads on unrelated same-size files.
    let large_survivors: Vec<usize> = if large_candidates.is_empty() {
        Vec::new()
    } else {
        let samples: Vec<(usize, Option<[u8; 32]>)> = large_candidates
            .par_iter()
            .map(|&i| {
                if cancelled.load(Ordering::Relaxed) {
                    return (i, None);
                }
                let e = &entries[i];
                (i, sample_hash(&e.path, e.size, e.is_symlink))
            })
            .collect();
        if cancelled.load(Ordering::Relaxed) {
            return None;
        }
        let mut by_sample: HashMap<[u8; 32], Vec<usize>> = HashMap::new();
        for (i, sample) in samples {
            if let Some(digest) = sample {
                by_sample.entry(digest).or_default().push(i);
            }
        }
        by_sample
            .into_values()
            .filter(|v| v.len() > 1)
            .flatten()
            .collect()
    };

    let mut candidates = small_candidates;
    candidates.extend(large_survivors);

    let candidates_total = candidates.len() as u64;
    // Tick after every file when candidate count is modest (e.g. a dozen
    // multi-GB ISOs) and throttle to at most every 32 files on huge sets.
    let report_step = (candidates_total / 128).clamp(1, 32);
    let hashed_so_far = AtomicU64::new(0);
    on_progress(DuplicateProgress {
        candidates_hashed: 0,
        candidates_total,
    });

    // Stage 2: hash surviving candidates in parallel. The check is inside the
    // closure, not around the whole stage: rayon still visits every remaining
    // item, but each one returns immediately instead of hashing, so an in-flight
    // scan drains in about the time the longest single file takes.
    let hashes: Vec<(usize, Option<String>)> = candidates
        .par_iter()
        .map(|&i| {
            if cancelled.load(Ordering::Relaxed) {
                return (i, None);
            }
            let e = &entries[i];
            let digest = hash_file(&e.path, e.size, e.is_symlink, cancelled);
            if cancelled.load(Ordering::Relaxed) {
                return (i, None);
            }
            let done = hashed_so_far.fetch_add(1, Ordering::Relaxed) + 1;
            if done == candidates_total || done.is_multiple_of(report_step) {
                on_progress(DuplicateProgress {
                    candidates_hashed: done,
                    candidates_total,
                });
            }
            (i, digest)
        })
        .collect();
    if cancelled.load(Ordering::Relaxed) {
        return None;
    }
    for (i, h) in hashes {
        if let Some(aliases) = aliases_by_rep.get(&i) {
            for &alias in aliases {
                entries[alias].hash = h.clone();
            }
        }
        entries[i].hash = h;
    }

    // Stage 3: bucket by hash. Only survivors hashed in THIS run carry a fresh
    // hash, and the eligibility check is repeated so a caller reusing entries
    // that already hold hashes from an earlier run can't smuggle them back in.
    let hashed_indices: HashSet<usize> = candidates.into_iter().collect();
    let mut by_hash: HashMap<&str, Vec<&FileEntry>> = HashMap::new();
    for (i, e) in entries.iter().enumerate() {
        match &e.hash {
            Some(h) if keep[i] && hashed_indices.contains(&i) => {
                by_hash.entry(h).or_default().push(e);
            }
            _ => continue,
        }
    }

    let mut sets: Vec<DuplicateSet> = by_hash
        .into_iter()
        .filter_map(|(hash, group)| {
            let group = one_entry_per_file_identity(group);
            if group.len() <= 1 {
                return None;
            }

            let size = group[0].size;
            let mut paths: Vec<std::path::PathBuf> = group.iter().map(|e| e.path.clone()).collect();
            paths.sort();
            Some(DuplicateSet {
                hash: hash.to_string(),
                size,
                wasted: size * (group.len() as u64 - 1),
                paths,
            })
        })
        .collect();

    sets.sort_by(|a, b| {
        b.wasted
            .cmp(&a.wasted)
            .then_with(|| a.paths.first().cmp(&b.paths.first()))
    }); // biggest wins first, deterministic tie-breaker
    Some(sets)
}

fn one_entry_per_file_identity(group: Vec<&FileEntry>) -> Vec<&FileEntry> {
    let mut seen = HashSet::new();
    group
        .into_iter()
        .filter(|entry| match entry.identity {
            Some(identity) => seen.insert(identity),
            None => true,
        })
        .collect()
}

fn open_verified_file(
    path: &std::path::Path,
    expected_size: u64,
    allow_symlink: bool,
) -> Option<std::fs::File> {
    if !allow_symlink
        && std::fs::symlink_metadata(path)
            .ok()?
            .file_type()
            .is_symlink()
    {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() != expected_size {
        return None;
    }
    Some(file)
}

fn sample_hash(path: &std::path::Path, size: u64, allow_symlink: bool) -> Option<[u8; 32]> {
    let mut file = open_verified_file(path, size, allow_symlink)?;
    let mut hasher = blake3::Hasher::new();
    hasher.update(&size.to_le_bytes());

    let mut buf = [0u8; PREHASH_SAMPLE_BYTES];
    let head_read = read_up_to(&mut file, &mut buf)?;
    if head_read != PREHASH_SAMPLE_BYTES {
        return None;
    }
    hasher.update(&buf[..head_read]);

    let tail_offset = size.saturating_sub(PREHASH_SAMPLE_BYTES as u64);
    if tail_offset > 0 {
        file.seek(SeekFrom::Start(tail_offset)).ok()?;
        let tail_read = read_up_to(&mut file, &mut buf)?;
        if tail_read != PREHASH_SAMPLE_BYTES {
            return None;
        }
        hasher.update(&buf[..tail_read]);
    }
    if file.metadata().ok()?.len() != size {
        return None;
    }
    Some(*hasher.finalize().as_bytes())
}

fn read_up_to(file: &mut std::fs::File, buf: &mut [u8]) -> Option<usize> {
    let mut total = 0;
    while total < buf.len() {
        match file.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => total += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
    }
    Some(total)
}

fn hash_file(
    path: &std::path::Path,
    size: u64,
    allow_symlink: bool,
    cancelled: &AtomicBool,
) -> Option<String> {
    let mut file = open_verified_file(path, size, allow_symlink)?;
    let mut hasher = blake3::Hasher::new();
    let mut total_read = 0u64;

    if size >= LARGE_HASH_MIN_SIZE {
        let mut buf = vec![0u8; LARGE_HASH_BUF_BYTES];
        loop {
            if cancelled.load(Ordering::Relaxed) {
                return None;
            }
            match file.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    total_read = total_read.saturating_add(n as u64);
                    if total_read > size {
                        return None;
                    }
                    hasher.update_rayon(&buf[..n]);
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => return None,
            }
        }
    } else {
        let mut buf = [0u8; SMALL_HASH_BUF_BYTES];
        loop {
            match file.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    total_read = total_read.saturating_add(n as u64);
                    if total_read > size {
                        return None;
                    }
                    hasher.update(&buf[..n]);
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => return None,
            }
        }
    }

    if total_read != size || file.metadata().ok()?.len() != size {
        return None;
    }
    Some(hasher.finalize().to_hex().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::{scan, ScanOptions, ScanProgress};
    use std::sync::Arc;

    #[test]
    fn detects_identical_content() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a"), b"same-bytes").unwrap();
        std::fs::write(dir.path().join("b"), b"same-bytes").unwrap();
        std::fs::write(dir.path().join("c"), b"different!").unwrap();

        let opts = ScanOptions {
            roots: vec![dir.path().to_path_buf()],
            ..Default::default()
        };
        let mut entries = scan(&opts, Arc::new(ScanProgress::default())).unwrap();
        let sets = find_duplicates(&mut entries);

        assert_eq!(sets.len(), 1);
        assert_eq!(sets[0].paths.len(), 2);
        assert_eq!(sets[0].wasted, 10);
    }

    #[test]
    fn hard_links_do_not_count_as_duplicate_copies() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        let b = dir.path().join("b");
        std::fs::write(&a, b"same-bytes").unwrap();
        std::fs::hard_link(&a, &b).unwrap();

        let opts = ScanOptions {
            roots: vec![dir.path().to_path_buf()],
            ..Default::default()
        };
        let mut entries = scan(&opts, Arc::new(ScanProgress::default())).unwrap();
        let sets = find_duplicates(&mut entries);

        assert!(sets.is_empty());
    }

    #[test]
    fn hard_links_shared_with_a_real_copy_count_once() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        let b = dir.path().join("b");
        let c = dir.path().join("c");
        std::fs::write(&a, b"same-bytes").unwrap();
        std::fs::hard_link(&a, &b).unwrap();
        std::fs::write(&c, b"same-bytes").unwrap();

        let opts = ScanOptions {
            roots: vec![dir.path().to_path_buf()],
            ..Default::default()
        };
        let mut entries = scan(&opts, Arc::new(ScanProgress::default())).unwrap();
        let sets = find_duplicates(&mut entries);

        assert_eq!(sets.len(), 1);
        assert_eq!(sets[0].paths.len(), 2);
        assert_eq!(sets[0].wasted, 10);
    }

    #[test]
    fn ineligible_entries_form_no_sets() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a"), b"same-bytes").unwrap();
        std::fs::write(dir.path().join("b"), b"same-bytes").unwrap();
        std::fs::write(dir.path().join("keep-a"), b"other-byte").unwrap();
        std::fs::write(dir.path().join("keep-b"), b"other-byte").unwrap();

        let opts = ScanOptions {
            roots: vec![dir.path().to_path_buf()],
            ..Default::default()
        };
        let mut entries = scan(&opts, Arc::new(ScanProgress::default())).unwrap();
        let never = AtomicBool::new(false);
        let sets = find_duplicates_filtered(
            &mut entries,
            |_, e| {
                e.path
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("keep"))
            },
            &never,
        )
        .unwrap();

        assert_eq!(sets.len(), 1);
        assert!(sets[0].paths.iter().all(|p| p
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("keep"))));
        // Excluded entries are never hashed, so they cost nothing either.
        for entry in &entries {
            if entry.path.file_name().is_some_and(|n| n == "a") {
                assert!(entry.hash.is_none());
            }
        }
    }

    #[test]
    fn stops_when_cancelled() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a"), b"same-bytes").unwrap();
        std::fs::write(dir.path().join("b"), b"same-bytes").unwrap();

        let opts = ScanOptions {
            roots: vec![dir.path().to_path_buf()],
            ..Default::default()
        };
        let mut entries = scan(&opts, Arc::new(ScanProgress::default())).unwrap();

        let cancelled = AtomicBool::new(true);
        assert!(find_duplicates_cancellable(&mut entries, &cancelled).is_none());
    }

    #[test]
    fn large_same_size_files_differing_in_head_or_tail_are_rejected_without_false_matches() {
        let dir = tempfile::tempdir().unwrap();
        let len = 128 * 1024;
        let a = vec![b'a'; len];
        let mut b = a.clone();
        b[0] = b'z';
        let mut c = a.clone();
        c[len - 1] = b'q';
        let d = a.clone();

        std::fs::write(dir.path().join("a.bin"), &a).unwrap();
        std::fs::write(dir.path().join("b.bin"), &b).unwrap();
        std::fs::write(dir.path().join("c.bin"), &c).unwrap();
        std::fs::write(dir.path().join("d.bin"), &d).unwrap();

        let opts = ScanOptions {
            roots: vec![dir.path().to_path_buf()],
            ..Default::default()
        };
        let mut entries = scan(&opts, Arc::new(ScanProgress::default())).unwrap();
        let never = AtomicBool::new(false);
        let events = std::sync::Mutex::new(Vec::new());
        let sets = find_duplicates_filtered_with_progress(
            &mut entries,
            |_, _| true,
            &never,
            |p| events.lock().unwrap().push(p),
        )
        .unwrap();

        assert_eq!(sets.len(), 1);
        assert_eq!(sets[0].paths.len(), 2);
        assert_eq!(sets[0].wasted, len as u64);

        let recorded = events.lock().unwrap();
        assert!(!recorded.is_empty());
        // Pre-hash eliminated b.bin and c.bin before full hashing, so only 2
        // surviving candidates needed full BLAKE3 reads.
        assert_eq!(recorded.first().unwrap().candidates_total, 2);
        assert_eq!(recorded.last().unwrap().candidates_hashed, 2);
    }

    #[test]
    fn large_same_size_files_matching_in_head_and_tail_but_differing_in_middle_do_not_pair() {
        let dir = tempfile::tempdir().unwrap();
        let len = 128 * 1024;
        let a = vec![b'x'; len];
        let mut b = a.clone();
        b[len / 2] = b'y';

        std::fs::write(dir.path().join("a.bin"), &a).unwrap();
        std::fs::write(dir.path().join("b.bin"), &b).unwrap();

        let opts = ScanOptions {
            roots: vec![dir.path().to_path_buf()],
            ..Default::default()
        };
        let mut entries = scan(&opts, Arc::new(ScanProgress::default())).unwrap();
        let sets = find_duplicates(&mut entries);

        assert!(sets.is_empty());
    }

    #[test]
    fn progress_ticks_on_every_candidate_for_modest_sets_and_propagates_hard_link_hashes() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("z_link.bin");
        let b = dir.path().join("a_link.bin");
        let c = dir.path().join("m_copy.bin");
        std::fs::write(&a, b"identical-payload").unwrap();
        std::fs::hard_link(&a, &b).unwrap();
        std::fs::write(&c, b"identical-payload").unwrap();

        let opts = ScanOptions {
            roots: vec![dir.path().to_path_buf()],
            ..Default::default()
        };
        let mut entries = scan(&opts, Arc::new(ScanProgress::default())).unwrap();
        // Force z_link before a_link to verify canonical representative choice.
        entries.sort_by(|x, y| y.path.cmp(&x.path));

        let never = AtomicBool::new(false);
        let events = std::sync::Mutex::new(Vec::new());
        let sets = find_duplicates_filtered_with_progress(
            &mut entries,
            |_, _| true,
            &never,
            |p| events.lock().unwrap().push(p),
        )
        .unwrap();

        assert_eq!(sets.len(), 1);
        assert_eq!(sets[0].paths, vec![b, c]);
        // Every eligible entry, including the hard-linked alias, carries the computed hash.
        assert!(entries.iter().all(|e| e.hash.is_some()));

        let recorded = events.lock().unwrap();
        // Initial 0/2 plus both individual completions (1/2 and 2/2).
        assert_eq!(recorded.len(), 3);
        assert_eq!(recorded[0].candidates_hashed, 0);
        assert_eq!(recorded[2].candidates_hashed, 2);
    }

    #[test]
    fn file_mutated_to_different_size_after_walk_is_not_paired_at_stale_size() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.log");
        let b = dir.path().join("b.log");
        std::fs::write(&a, b"1234567890").unwrap();
        std::fs::write(&b, b"1234567890").unwrap();

        let opts = ScanOptions {
            roots: vec![dir.path().to_path_buf()],
            ..Default::default()
        };
        let mut entries = scan(&opts, Arc::new(ScanProgress::default())).unwrap();

        // Both files shrink to 0 bytes after the walk recorded size=10.
        std::fs::write(&a, b"").unwrap();
        std::fs::write(&b, b"").unwrap();

        let sets = find_duplicates(&mut entries);
        assert!(sets.is_empty());
    }

    #[test]
    fn reused_entries_clear_stale_hashes_and_large_files_hash_via_chunked_streaming() {
        let dir = tempfile::tempdir().unwrap();
        // >= 256 KiB exercises the large-file chunked `update_rayon` path.
        let payload = vec![0x5Au8; 320 * 1024];
        let a = dir.path().join("large_a.iso");
        let b = dir.path().join("large_b.iso");
        let unique = dir.path().join("unique.txt");
        std::fs::write(&a, &payload).unwrap();
        std::fs::write(&b, &payload).unwrap();
        std::fs::write(&unique, b"only-one").unwrap();

        let opts = ScanOptions {
            roots: vec![dir.path().to_path_buf()],
            ..Default::default()
        };
        let mut entries = scan(&opts, Arc::new(ScanProgress::default())).unwrap();
        for e in &mut entries {
            e.hash = Some("stale-hash-from-earlier-run".into());
        }

        let sets = find_duplicates(&mut entries);
        assert_eq!(sets.len(), 1);
        assert_eq!(sets[0].size, payload.len() as u64);

        let unique_entry = entries.iter().find(|e| e.path == unique).unwrap();
        assert!(
            unique_entry.hash.is_none(),
            "unique-size entries must not retain stale hashes from earlier runs"
        );
    }

    #[cfg(unix)]
    #[test]
    fn post_walk_symlink_swap_is_not_followed_when_entry_was_regular_file() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("outside_target.bin");
        let a = dir.path().join("a.bin");
        let b = dir.path().join("b.bin");
        std::fs::write(&target, b"secret-identical").unwrap();
        std::fs::write(&a, b"secret-identical").unwrap();
        std::fs::write(&b, b"before-swap-1234").unwrap();

        let opts = ScanOptions {
            roots: vec![dir.path().to_path_buf()],
            follow_symlinks: false,
            ..Default::default()
        };
        let mut entries = scan(&opts, Arc::new(ScanProgress::default())).unwrap();
        // Exclude `outside_target.bin` so only `a.bin` and `b.bin` are compared,
        // then swap `b.bin` on disk for a symlink to `outside_target.bin`.
        entries.retain(|e| e.path != target);
        std::fs::remove_file(&b).unwrap();
        std::os::unix::fs::symlink(&target, &b).unwrap();

        let sets = find_duplicates(&mut entries);
        assert!(
            sets.is_empty(),
            "regular-file entry replaced by a symlink post-walk must not be followed"
        );
    }
}
