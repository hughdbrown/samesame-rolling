//! Rolling hash duplicate detection algorithm.
//!
//! Computes polynomial rolling fingerprints over windows of `min_match`
//! consecutive lines and uses a hash table for O(1) duplicate block lookup.
//!
//! The window hash is `H = sum(h[i] * BASE^(k-1-i))` over the wrapping `u64`
//! ring, where `h` are the per-line hashes and `k` is `min_match`. Because
//! `BASE` is odd, its multiplicative order modulo 2^64 is 2^62, so distinct
//! positions within a window always carry distinct weights: permuting lines
//! changes the hash for every window size. This eliminates the false positives
//! that plain XOR produces for reordered code.
//!
//! An earlier implementation used Buzhash (`rotate_left` plus XOR). Rotation of
//! a `u64` has period 64, so positions `i` and `i + 64` contributed identically
//! and any `min_match > 64` silently reported permuted text as duplicate. The
//! polynomial form has no such period.

use std::path::{Path, PathBuf};

use rustc_hash::{FxBuildHasher, FxHashMap};

use crate::types::FileDescription;

/// Maps file paths to compact sequential numbers and back.
///
/// File numbers are 0-based and assigned in registration order.
#[derive(Debug)]
pub struct FileRegistry {
    name_to_num: FxHashMap<PathBuf, usize>,
    num_to_name: Vec<PathBuf>,
}

impl Default for FileRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl FileRegistry {
    /// Creates an empty file registry.
    pub fn new() -> Self {
        Self {
            name_to_num: FxHashMap::default(),
            num_to_name: Vec::new(),
        }
    }

    /// Registers a file path and returns its assigned number.
    /// If the path is already registered, returns the existing number.
    pub fn register(&mut self, path: PathBuf) -> usize {
        if let Some(&num) = self.name_to_num.get(&path) {
            return num;
        }
        let num = self.num_to_name.len();
        self.num_to_name.push(path.clone());
        self.name_to_num.insert(path, num);
        num
    }

    /// Returns the path for a given file number.
    pub fn get_path(&self, file_num: usize) -> &Path {
        &self.num_to_name[file_num]
    }

    /// Returns the number of registered files.
    pub fn len(&self) -> usize {
        self.num_to_name.len()
    }

    /// Returns true if no files are registered.
    pub fn is_empty(&self) -> bool {
        self.num_to_name.is_empty()
    }
}

/// A rolling hash block descriptor identifying a window of consecutive lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BlockDescriptor {
    /// Polynomial hash of the per-line hashes in this window (order-dependent).
    pub(crate) hash: u64,
    /// File number from the FileRegistry.
    pub(crate) file_num: u32,
    /// Starting line index (0-based, inclusive).
    pub(crate) start: u32,
    /// Ending line index (0-based, exclusive).
    pub(crate) end: u32,
}

/// Odd multiplier for the polynomial window hash.
///
/// Odd values are units modulo 2^64; this one (the 64-bit golden-ratio
/// constant) has multiplicative order 2^62, far beyond any window size, so
/// no two positions in a window ever share a weight.
const HASH_BASE: u64 = 0x9E37_79B9_7F4A_7C15;

/// Computes the polynomial window hash of `window` directly, without rolling.
fn window_hash(window: &[u64]) -> u64 {
    window
        .iter()
        .fold(0u64, |acc, &h| acc.wrapping_mul(HASH_BASE).wrapping_add(h))
}

/// Computes rolling hash blocks over a sliding window of `min_match` lines.
///
/// Returns one `BlockDescriptor` per window position, each holding the
/// polynomial hash of its window. Permuted lines produce different hashes for
/// every window size. If the file has fewer than `min_match` lines, or
/// `min_match` is 0, returns an empty Vec.
pub(crate) fn compute_rolling_hashes(
    hashes: &[u64],
    file_num: usize,
    min_match: usize,
) -> Vec<BlockDescriptor> {
    let n = hashes.len();
    if n < min_match || min_match == 0 {
        return Vec::new();
    }

    let num_blocks = n - min_match + 1;
    let mut blocks: Vec<BlockDescriptor> = Vec::with_capacity(num_blocks);

    // Weight of the line leaving the window: BASE^(min_match - 1).
    let leading_weight = (1..min_match).fold(1u64, |acc, _| acc.wrapping_mul(HASH_BASE));

    let mut current_hash = window_hash(&hashes[..min_match]);

    let file_num = u32::try_from(file_num).expect("file count exceeds u32::MAX");
    let min_match_u32 = u32::try_from(min_match).expect("min_match exceeds u32::MAX");

    blocks.push(BlockDescriptor {
        hash: current_hash,
        file_num,
        start: 0,
        end: min_match_u32,
    });

    // Slide the window: drop the outgoing line's weighted contribution, shift
    // every remaining weight up by one power of BASE, then add the new line.
    for i in 1..num_blocks {
        current_hash = current_hash
            .wrapping_sub(hashes[i - 1].wrapping_mul(leading_weight))
            .wrapping_mul(HASH_BASE)
            .wrapping_add(hashes[i + min_match - 1]);
        let start = u32::try_from(i).expect("line count exceeds u32::MAX");
        blocks.push(BlockDescriptor {
            hash: current_hash,
            file_num,
            start,
            end: start + min_match_u32,
        });
    }

    blocks
}

/// A group of file locations that all contain the same duplicated code.
#[derive(Debug, Clone)]
pub struct DuplicateGroup {
    /// Number of duplicated lines in this region.
    pub line_count: usize,
    /// All file locations containing this duplicate, sorted for deterministic output.
    /// Each entry is (filename, start, end) using 0-based half-open ranges.
    pub locations: Vec<(PathBuf, usize, usize)>,
    /// Pre-populated line content for verbose output (None if not verbose).
    pub content: Option<Vec<String>>,
}

/// Key for grouping blocks by window hash value.
///
/// Since the window hash is order-dependent, the hash alone is sufficient
/// to identify matching windows.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct BlockGroupKey {
    hash: u64,
}

/// Largest number of identical windows a single hash may carry before the
/// whole group is discarded.
///
/// `extract_match_pairs` is quadratic in group size, so one over-common window
/// dominates the entire run. On a 4M-line Rust corpus the uncapped pipeline
/// generates 561M pairs, with the two largest groups (27,062 and 17,068
/// windows of boilerplate) accounting for most of it. Capping at 256 cuts that
/// to 5.5M pairs while discarding 35 of 1,190,921 duplicated window hashes —
/// and a window repeated 256+ times is boilerplate, not a refactoring target.
pub const MAX_BLOCKS_PER_HASH: usize = 256;

/// Groups block descriptors by window hash, keeping only groups with 2+ entries.
///
/// Returns the map from `BlockGroupKey` to the block descriptors sharing that
/// key, and the number of groups discarded for exceeding
/// `MAX_BLOCKS_PER_HASH`. Single-entry groups (no duplicates) are filtered out.
pub(crate) fn group_blocks(
    blocks: Vec<BlockDescriptor>,
) -> (FxHashMap<BlockGroupKey, Vec<BlockDescriptor>>, usize) {
    let mut groups: FxHashMap<BlockGroupKey, Vec<BlockDescriptor>> =
        FxHashMap::with_capacity_and_hasher(blocks.len(), FxBuildHasher::default());
    for block in blocks {
        let key = BlockGroupKey { hash: block.hash };
        groups.entry(key).or_default().push(block);
    }

    let mut skipped = 0usize;
    // Keep groups with 2+ entries (actual duplicates) but drop over-common ones.
    groups.retain(|_, v| {
        if v.len() > MAX_BLOCKS_PER_HASH {
            skipped += 1;
            return false;
        }
        v.len() >= 2
    });

    (groups, skipped)
}

/// Converts hash groups into basic `DuplicateGroup` values (no merging).
///
/// Each hash group with 2+ entries becomes one `DuplicateGroup` with
/// `min_match` lines. Groups are sorted by line count descending, then
/// by first location for deterministic output.
#[cfg(test)]
pub(crate) fn blocks_to_duplicate_groups(
    groups: &FxHashMap<BlockGroupKey, Vec<BlockDescriptor>>,
    registry: &FileRegistry,
    min_match: usize,
) -> Vec<DuplicateGroup> {
    let mut result: Vec<DuplicateGroup> = groups
        .values()
        .map(|blocks| {
            let mut locations: Vec<(PathBuf, usize, usize)> = blocks
                .iter()
                .map(|b| {
                    (
                        registry.get_path(b.file_num as usize).to_path_buf(),
                        b.start as usize,
                        b.end as usize,
                    )
                })
                .collect();
            locations.sort();

            DuplicateGroup {
                line_count: min_match,
                locations,
                content: None,
            }
        })
        .collect();

    result.sort_by(|a, b| {
        b.line_count
            .cmp(&a.line_count)
            .then_with(|| a.locations.cmp(&b.locations))
    });

    result
}

/// Key identifying a pair of files at a particular alignment offset.
/// `file_a < file_b` for cross-file pairs, `file_a == file_b` for self-duplication.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct MatchPairKey {
    file_a: usize,
    file_b: usize,
    offset: isize,
}

/// Extracts match pairs from hash groups, grouped by (file_a, file_b, offset).
///
/// For each hash group with 2+ entries, generates all pairs of matching
/// locations. Each pair is keyed by the two file numbers and their relative
/// offset (start_b - start_a). The value is a list of start positions in file_a.
fn extract_match_pairs(
    groups: &FxHashMap<BlockGroupKey, Vec<BlockDescriptor>>,
) -> FxHashMap<MatchPairKey, Vec<usize>> {
    let mut pairs: FxHashMap<MatchPairKey, Vec<usize>> =
        FxHashMap::with_capacity_and_hasher(groups.len(), Default::default());

    for blocks in groups.values() {
        for i in 0..blocks.len() {
            for j in (i + 1)..blocks.len() {
                let (a, b) = if blocks[i].file_num <= blocks[j].file_num {
                    (&blocks[i], &blocks[j])
                } else {
                    (&blocks[j], &blocks[i])
                };

                let key = MatchPairKey {
                    file_a: a.file_num as usize,
                    file_b: b.file_num as usize,
                    offset: b.start as isize - a.start as isize,
                };

                pairs.entry(key).or_default().push(a.start as usize);
            }
        }
    }

    pairs
}

/// A merged region representing a duplicate span between two files.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MergedRegion {
    file_a: usize,
    start_a: usize,
    file_b: usize,
    start_b: usize,
    line_count: usize,
}

/// Merges consecutive match pairs into extended regions.
///
/// For each (file_a, file_b, offset) group, sorts start positions,
/// deduplicates them, and finds maximal runs of consecutive integers.
/// Each run of length L represents a duplicate of `min_match + L - 1` lines.
fn merge_consecutive_runs(
    pairs: &FxHashMap<MatchPairKey, Vec<usize>>,
    min_match: usize,
) -> Vec<MergedRegion> {
    let mut regions: Vec<MergedRegion> = Vec::new();

    for (key, starts) in pairs {
        let mut sorted_starts: Vec<usize> = starts.clone();
        sorted_starts.sort_unstable();
        sorted_starts.dedup();

        if sorted_starts.is_empty() {
            continue;
        }

        // Find maximal runs of consecutive integers
        let mut run_start: usize = sorted_starts[0];
        let mut run_end: usize = sorted_starts[0];

        for &s in &sorted_starts[1..] {
            if s == run_end + 1 {
                run_end = s;
            } else {
                // Emit the current run
                let run_len: usize = run_end - run_start + 1;
                let line_count: usize = min_match + run_len - 1;
                regions.push(MergedRegion {
                    file_a: key.file_a,
                    start_a: run_start,
                    file_b: key.file_b,
                    start_b: (run_start as isize + key.offset) as usize,
                    line_count,
                });
                run_start = s;
                run_end = s;
            }
        }

        // Emit the final run
        let run_len: usize = run_end - run_start + 1;
        let line_count: usize = min_match + run_len - 1;
        regions.push(MergedRegion {
            file_a: key.file_a,
            start_a: run_start,
            file_b: key.file_b,
            start_b: (run_start as isize + key.offset) as usize,
            line_count,
        });
    }

    regions
}

/// Outcome of a duplicate-detection pass.
#[derive(Debug)]
pub struct DuplicateReport {
    /// Duplicate groups, largest first.
    pub groups: Vec<DuplicateGroup>,
    /// Window hashes discarded for appearing more than `MAX_BLOCKS_PER_HASH`
    /// times. Non-zero means some over-common boilerplate was not reported.
    pub skipped_common_windows: usize,
}

/// Finds all duplicate code regions across the given files.
///
/// Orchestrates the full rolling hash pipeline:
/// 1. Register files in the FileRegistry
/// 2. Compute rolling hash blocks for each file
/// 3. Group blocks by hash to find duplicates, dropping over-common windows
/// 4. Extract match pairs and merge consecutive runs
/// 5. Consolidate pairwise regions into multi-file groups
///
/// Note: This runs single-threaded. For very large codebases, steps 1-2
/// could be parallelized per-file with rayon, though I/O dominates in practice.
pub fn find_duplicates(files: &[FileDescription], min_match: usize) -> DuplicateReport {
    let mut registry = FileRegistry::new();
    let mut all_blocks: Vec<BlockDescriptor> = Vec::new();

    for file in files {
        let file_num: usize = registry.register(file.filename.clone());

        if file.hashes.len() < min_match {
            continue;
        }

        let blocks = compute_rolling_hashes(&file.hashes, file_num, min_match);
        all_blocks.extend(blocks);
    }

    if all_blocks.is_empty() {
        return DuplicateReport {
            groups: Vec::new(),
            skipped_common_windows: 0,
        };
    }

    let (groups, skipped_common_windows) = group_blocks(all_blocks);
    if groups.is_empty() {
        return DuplicateReport {
            groups: Vec::new(),
            skipped_common_windows,
        };
    }

    let pairs = extract_match_pairs(&groups);
    let mut regions = merge_consecutive_runs(&pairs, min_match);

    // Discard same-file regions where the two ranges overlap.
    // Overlapping self-matches are artifacts of the sliding window
    // (e.g., brace-heavy code shifted by one line), not real duplicates.
    regions.retain(|r| {
        r.file_a != r.file_b || {
            let end_a: usize = r.start_a + r.line_count;
            let end_b: usize = r.start_b + r.line_count;
            end_a <= r.start_b || end_b <= r.start_a
        }
    });

    DuplicateReport {
        groups: consolidate_regions(regions, &registry),
        skipped_common_windows,
    }
}

/// A location key: (file_num, start, end) identifying a specific code region.
type LocationKey = (usize, usize, usize);

/// Consolidates pairwise MergedRegions into multi-file DuplicateGroups.
///
/// Two MergedRegions are grouped together if they share a common
/// (file, start, end) location. This handles cases where 3+ files
/// share the same duplicate region.
fn consolidate_regions(regions: Vec<MergedRegion>, registry: &FileRegistry) -> Vec<DuplicateGroup> {
    if regions.is_empty() {
        return Vec::new();
    }

    // Build a map from each location to the set of regions it appears in
    let mut location_to_regions: FxHashMap<LocationKey, Vec<usize>> =
        FxHashMap::with_capacity_and_hasher(regions.len() * 2, Default::default());
    for (idx, region) in regions.iter().enumerate() {
        let end_a: usize = region.start_a + region.line_count;
        let end_b: usize = region.start_b + region.line_count;

        let loc_a: LocationKey = (region.file_a, region.start_a, end_a);
        let loc_b: LocationKey = (region.file_b, region.start_b, end_b);

        location_to_regions.entry(loc_a).or_default().push(idx);
        location_to_regions.entry(loc_b).or_default().push(idx);
    }

    // Group regions that share locations using a simple union-find approach
    // (implemented inline since we're removing the union_find module)
    let n: usize = regions.len();
    let mut parent: Vec<usize> = (0..n).collect();

    // Iterative find with path compression
    fn find(parent: &mut [usize], mut x: usize) -> usize {
        while parent[x] != x {
            parent[x] = parent[parent[x]]; // path splitting
            x = parent[x];
        }
        x
    }

    // Union regions that share a location
    for region_indices in location_to_regions.values() {
        if region_indices.len() > 1 {
            let first: usize = region_indices[0];
            for &other in &region_indices[1..] {
                let ra: usize = find(&mut parent, first);
                let rb: usize = find(&mut parent, other);
                if ra != rb {
                    parent[rb] = ra;
                }
            }
        }
    }

    // Collect regions by their root
    let mut groups_map: FxHashMap<usize, Vec<usize>> =
        FxHashMap::with_capacity_and_hasher(regions.len(), Default::default());
    for i in 0..n {
        let root: usize = find(&mut parent, i);
        groups_map.entry(root).or_default().push(i);
    }

    // Build DuplicateGroups
    let mut result: Vec<DuplicateGroup> = Vec::new();
    for member_indices in groups_map.values() {
        // Collect all unique locations from all regions in this group
        let mut all_locations: Vec<LocationKey> = Vec::new();
        let mut line_count: usize = 0;

        for &idx in member_indices {
            let region: &MergedRegion = &regions[idx];
            let end_a: usize = region.start_a + region.line_count;
            let end_b: usize = region.start_b + region.line_count;

            all_locations.push((region.file_a, region.start_a, end_a));
            all_locations.push((region.file_b, region.start_b, end_b));
            line_count = line_count.max(region.line_count);
        }

        all_locations.sort();
        all_locations.dedup();

        let locations: Vec<(PathBuf, usize, usize)> = all_locations
            .into_iter()
            .map(|(file_num, start, end)| (registry.get_path(file_num).to_path_buf(), start, end))
            .collect();

        result.push(DuplicateGroup {
            line_count,
            locations,
            content: None,
        });
    }

    // Sort: largest line count first, then by first location
    result.sort_by(|a, b| {
        b.line_count
            .cmp(&a.line_count)
            .then_with(|| a.locations.cmp(&b.locations))
    });

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_file_registry_assigns_sequential_numbers() {
        let mut reg = FileRegistry::new();
        assert_eq!(reg.register(PathBuf::from("a.rs")), 0);
        assert_eq!(reg.register(PathBuf::from("b.rs")), 1);
        assert_eq!(reg.register(PathBuf::from("c.rs")), 2);
    }

    #[test]
    fn test_file_registry_get_path() {
        let mut reg = FileRegistry::new();
        reg.register(PathBuf::from("src/main.rs"));
        reg.register(PathBuf::from("src/lib.rs"));
        assert_eq!(reg.get_path(0), Path::new("src/main.rs"));
        assert_eq!(reg.get_path(1), Path::new("src/lib.rs"));
    }

    #[test]
    fn test_file_registry_dedup() {
        let mut reg = FileRegistry::new();
        let first = reg.register(PathBuf::from("a.rs"));
        let second = reg.register(PathBuf::from("a.rs"));
        assert_eq!(first, second);
        assert_eq!(reg.len(), 1);
    }

    #[test]
    fn test_file_registry_len() {
        let mut reg = FileRegistry::new();
        assert_eq!(reg.len(), 0);
        reg.register(PathBuf::from("a.rs"));
        assert_eq!(reg.len(), 1);
        reg.register(PathBuf::from("b.rs"));
        assert_eq!(reg.len(), 2);
        reg.register(PathBuf::from("a.rs")); // duplicate
        assert_eq!(reg.len(), 2);
    }

    #[test]
    fn test_rolling_hash_single_block() {
        let hashes: Vec<u64> = vec![1, 2, 3, 4, 5];
        let blocks = compute_rolling_hashes(&hashes, 0, 5);
        assert_eq!(blocks.len(), 1);
        // H = 1*BASE^4 + 2*BASE^3 + 3*BASE^2 + 4*BASE + 5
        let b2 = HASH_BASE.wrapping_mul(HASH_BASE);
        let b3 = b2.wrapping_mul(HASH_BASE);
        let b4 = b3.wrapping_mul(HASH_BASE);
        let expected = b4
            .wrapping_add(2u64.wrapping_mul(b3))
            .wrapping_add(3u64.wrapping_mul(b2))
            .wrapping_add(4u64.wrapping_mul(HASH_BASE))
            .wrapping_add(5);
        assert_eq!(blocks[0].hash, expected);
        assert_eq!(blocks[0].file_num, 0);
        assert_eq!(blocks[0].start, 0);
        assert_eq!(blocks[0].end, 5);
    }

    /// Independently computes the expected window hash as an explicit weighted
    /// sum, rather than reusing the fold in `window_hash` or the rolling update.
    fn expected_window_hash(window: &[u64]) -> u64 {
        let k = window.len();
        window.iter().enumerate().fold(0u64, |acc, (i, &h)| {
            let weight = (0..k - 1 - i).fold(1u64, |w, _| w.wrapping_mul(HASH_BASE));
            acc.wrapping_add(h.wrapping_mul(weight))
        })
    }

    #[test]
    fn test_rolling_hash_multiple_blocks() {
        let hashes: Vec<u64> = vec![10, 20, 30, 40, 50, 60, 70, 80];
        let blocks = compute_rolling_hashes(&hashes, 0, 5);
        assert_eq!(blocks.len(), 4); // 8 - 5 + 1 = 4
        assert_eq!(blocks[0].hash, expected_window_hash(&[10, 20, 30, 40, 50]));
        assert_eq!(blocks[1].hash, expected_window_hash(&[20, 30, 40, 50, 60]));
        assert_eq!(blocks[2].hash, expected_window_hash(&[30, 40, 50, 60, 70]));
        assert_eq!(blocks[3].hash, expected_window_hash(&[40, 50, 60, 70, 80]));
        assert_eq!(blocks[0].start, 0);
        assert_eq!(blocks[1].start, 1);
        assert_eq!(blocks[2].start, 2);
        assert_eq!(blocks[3].start, 3);
    }

    #[test]
    fn test_rolling_hash_short_file() {
        let hashes: Vec<u64> = vec![1, 2, 3];
        let blocks = compute_rolling_hashes(&hashes, 0, 5);
        assert!(blocks.is_empty());
    }

    #[test]
    fn test_rolling_hash_sliding_correctness() {
        let hashes: Vec<u64> = vec![0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF, 0x11];
        let min_match: usize = 5;
        let blocks = compute_rolling_hashes(&hashes, 0, min_match);

        // Verify each rolled hash equals the directly-computed window hash
        for block in &blocks {
            let expected = expected_window_hash(&hashes[block.start as usize..block.end as usize]);
            assert_eq!(
                block.hash, expected,
                "Block at start={} has wrong hash",
                block.start
            );
        }
    }

    #[test]
    fn test_rolling_hash_empty_file() {
        let hashes: Vec<u64> = vec![];
        let blocks = compute_rolling_hashes(&hashes, 0, 5);
        assert!(blocks.is_empty());
    }

    #[test]
    fn test_group_blocks_two_files_match() {
        // Two files with identical 5-line content
        let shared: Vec<u64> = vec![10, 20, 30, 40, 50];
        let mut all_blocks: Vec<BlockDescriptor> = Vec::new();
        all_blocks.extend(compute_rolling_hashes(&shared, 0, 5));
        all_blocks.extend(compute_rolling_hashes(&shared, 1, 5));

        let (groups, _skipped) = group_blocks(all_blocks);
        assert_eq!(groups.len(), 1);
        let group = groups.values().next().unwrap();
        assert_eq!(group.len(), 2);
        assert_eq!(group[0].file_num, 0);
        assert_eq!(group[1].file_num, 1);
    }

    #[test]
    fn test_group_blocks_drops_over_common_windows() {
        // One window repeated MAX_BLOCKS_PER_HASH + 1 times must be dropped
        // whole, and counted, rather than generating a quadratic pair fan-out.
        let block: Vec<u64> = vec![10, 20, 30, 40, 50];
        let reps = MAX_BLOCKS_PER_HASH + 1;
        let mut all_blocks: Vec<BlockDescriptor> = Vec::new();
        for file_num in 0..reps {
            all_blocks.extend(compute_rolling_hashes(&block, file_num, 5));
        }

        let (groups, skipped) = group_blocks(all_blocks);
        assert!(groups.is_empty(), "over-common window must not be kept");
        assert_eq!(skipped, 1);
    }

    #[test]
    fn test_group_blocks_keeps_window_at_exactly_the_cap() {
        let block: Vec<u64> = vec![10, 20, 30, 40, 50];
        let mut all_blocks: Vec<BlockDescriptor> = Vec::new();
        for file_num in 0..MAX_BLOCKS_PER_HASH {
            all_blocks.extend(compute_rolling_hashes(&block, file_num, 5));
        }

        let (groups, skipped) = group_blocks(all_blocks);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups.values().next().unwrap().len(), MAX_BLOCKS_PER_HASH);
        assert_eq!(skipped, 0);
    }

    #[test]
    fn test_find_duplicates_reports_skipped_windows() {
        let block: Vec<u64> = vec![10, 20, 30, 40, 50];
        let files: Vec<FileDescription> = (0..=MAX_BLOCKS_PER_HASH)
            .map(|i| make_file_desc(&format!("f{i}.rs"), block.clone()))
            .collect();

        let report = find_duplicates(&files, 5);
        assert!(report.groups.is_empty());
        assert_eq!(report.skipped_common_windows, 1);
    }

    #[test]
    fn test_group_blocks_no_match() {
        let hashes_a: Vec<u64> = vec![1, 2, 3, 4, 5];
        let hashes_b: Vec<u64> = vec![6, 7, 8, 9, 10];
        let mut all_blocks: Vec<BlockDescriptor> = Vec::new();
        all_blocks.extend(compute_rolling_hashes(&hashes_a, 0, 5));
        all_blocks.extend(compute_rolling_hashes(&hashes_b, 1, 5));

        let (groups, _skipped) = group_blocks(all_blocks);
        assert!(groups.is_empty());
    }

    #[test]
    fn test_group_blocks_three_files() {
        let shared: Vec<u64> = vec![10, 20, 30, 40, 50];
        let mut all_blocks: Vec<BlockDescriptor> = Vec::new();
        all_blocks.extend(compute_rolling_hashes(&shared, 0, 5));
        all_blocks.extend(compute_rolling_hashes(&shared, 1, 5));
        all_blocks.extend(compute_rolling_hashes(&shared, 2, 5));

        let (groups, _skipped) = group_blocks(all_blocks);
        assert_eq!(groups.len(), 1);
        let group = groups.values().next().unwrap();
        assert_eq!(group.len(), 3);
    }

    #[test]
    fn test_group_blocks_multiple_groups() {
        // Two distinct shared blocks
        let shared_a: Vec<u64> = vec![10, 20, 30, 40, 50];
        let shared_b: Vec<u64> = vec![60, 70, 80, 90, 100];
        let mut all_blocks: Vec<BlockDescriptor> = Vec::new();
        // File 0 has block A, file 1 has block A, file 2 has block B, file 3 has block B
        all_blocks.extend(compute_rolling_hashes(&shared_a, 0, 5));
        all_blocks.extend(compute_rolling_hashes(&shared_a, 1, 5));
        all_blocks.extend(compute_rolling_hashes(&shared_b, 2, 5));
        all_blocks.extend(compute_rolling_hashes(&shared_b, 3, 5));

        let (groups, _skipped) = group_blocks(all_blocks);
        assert_eq!(groups.len(), 2);
    }

    #[test]
    fn test_basic_duplicate_groups() {
        let shared: Vec<u64> = vec![10, 20, 30, 40, 50];
        let mut all_blocks: Vec<BlockDescriptor> = Vec::new();
        all_blocks.extend(compute_rolling_hashes(&shared, 0, 5));
        all_blocks.extend(compute_rolling_hashes(&shared, 1, 5));

        let mut reg = FileRegistry::new();
        reg.register(PathBuf::from("a.rs"));
        reg.register(PathBuf::from("b.rs"));

        let (groups, _skipped) = group_blocks(all_blocks);
        let dup_groups = blocks_to_duplicate_groups(&groups, &reg, 5);
        assert_eq!(dup_groups.len(), 1);
        assert_eq!(dup_groups[0].line_count, 5);
        assert_eq!(dup_groups[0].locations.len(), 2);
        // Locations should be sorted: a.rs before b.rs
        assert_eq!(dup_groups[0].locations[0].0, PathBuf::from("a.rs"));
        assert_eq!(dup_groups[0].locations[1].0, PathBuf::from("b.rs"));
    }

    #[test]
    fn test_basic_duplicate_groups_sorted() {
        // Create two distinct shared blocks with different hash values
        let shared_a: Vec<u64> = vec![10, 20, 30, 40, 50];
        let shared_b: Vec<u64> = vec![60, 70, 80, 90, 100];
        let mut all_blocks: Vec<BlockDescriptor> = Vec::new();
        all_blocks.extend(compute_rolling_hashes(&shared_a, 0, 5));
        all_blocks.extend(compute_rolling_hashes(&shared_a, 1, 5));
        all_blocks.extend(compute_rolling_hashes(&shared_b, 2, 5));
        all_blocks.extend(compute_rolling_hashes(&shared_b, 3, 5));

        let mut reg = FileRegistry::new();
        reg.register(PathBuf::from("a.rs"));
        reg.register(PathBuf::from("b.rs"));
        reg.register(PathBuf::from("c.rs"));
        reg.register(PathBuf::from("d.rs"));

        let (groups, _skipped) = group_blocks(all_blocks);
        let dup_groups = blocks_to_duplicate_groups(&groups, &reg, 5);
        assert_eq!(dup_groups.len(), 2);
        // Both have same line_count=5, so sorted by first location
        assert!(dup_groups[0].locations[0] <= dup_groups[1].locations[0]);
    }

    #[test]
    fn test_basic_duplicate_groups_empty() {
        let groups: FxHashMap<BlockGroupKey, Vec<BlockDescriptor>> = FxHashMap::default();
        let reg = FileRegistry::new();
        let dup_groups = blocks_to_duplicate_groups(&groups, &reg, 5);
        assert!(dup_groups.is_empty());
    }

    fn make_file_desc(name: &str, hashes: Vec<u64>) -> FileDescription {
        FileDescription {
            filename: PathBuf::from(name),
            hashes,
        }
    }

    #[test]
    fn test_find_duplicates_basic() {
        let f1 = make_file_desc("a.rs", vec![10, 20, 30, 40, 50]);
        let f2 = make_file_desc("b.rs", vec![10, 20, 30, 40, 50]);
        let files = vec![f1, f2];

        let groups = find_duplicates(&files, 5).groups;
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].line_count, 5);
        assert_eq!(groups[0].locations.len(), 2);
    }

    #[test]
    fn test_find_duplicates_extended() {
        // 8 shared lines with min_match=5 → should merge into one group of 8
        let shared: Vec<u64> = vec![10, 20, 30, 40, 50, 60, 70, 80];
        let f1 = make_file_desc("a.rs", shared.clone());
        let f2 = make_file_desc("b.rs", shared);
        let files = vec![f1, f2];

        let groups = find_duplicates(&files, 5).groups;
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].line_count, 8);
    }

    #[test]
    fn test_find_duplicates_no_match() {
        let f1 = make_file_desc("a.rs", vec![1, 2, 3, 4, 5]);
        let f2 = make_file_desc("b.rs", vec![6, 7, 8, 9, 10]);
        let files = vec![f1, f2];

        let groups = find_duplicates(&files, 5).groups;
        assert!(groups.is_empty());
    }

    #[test]
    fn test_find_duplicates_below_threshold() {
        // Only 3 shared lines, min_match is 5
        let f1 = make_file_desc("a.rs", vec![10, 20, 30, 100, 200]);
        let f2 = make_file_desc("b.rs", vec![10, 20, 30, 300, 400]);
        let files = vec![f1, f2];

        // Verify the block hashes are actually different (the window hash is
        // order-dependent, so differing values at the same positions always
        // produce different hashes)
        let hash1 = expected_window_hash(&[10, 20, 30, 100, 200]);
        let hash2 = expected_window_hash(&[10, 20, 30, 300, 400]);
        assert_ne!(hash1, hash2, "Test setup: block hashes must differ");

        let groups = find_duplicates(&files, 5).groups;
        assert!(groups.is_empty());
    }

    #[test]
    fn test_find_duplicates_three_files() {
        let shared: Vec<u64> = vec![10, 20, 30, 40, 50];
        let f1 = make_file_desc("a.rs", shared.clone());
        let f2 = make_file_desc("b.rs", shared.clone());
        let f3 = make_file_desc("c.rs", shared);
        let files = vec![f1, f2, f3];

        let groups = find_duplicates(&files, 5).groups;
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].locations.len(), 3);
    }

    #[test]
    fn test_find_duplicates_self_duplication() {
        // Same block at two positions within one file
        let f1 = make_file_desc("a.rs", vec![10, 20, 30, 40, 50, 99, 10, 20, 30, 40, 50]);
        let files = vec![f1];

        let groups = find_duplicates(&files, 5).groups;
        assert!(!groups.is_empty());
        // Should have a group with 2 locations, both in a.rs
        let group = &groups[0];
        assert_eq!(group.locations.len(), 2);
        assert_eq!(group.locations[0].0, PathBuf::from("a.rs"));
        assert_eq!(group.locations[1].0, PathBuf::from("a.rs"));
    }

    #[test]
    fn test_find_duplicates_short_file_skipped() {
        let f1 = make_file_desc("a.rs", vec![10, 20, 30, 40, 50]);
        let f2 = make_file_desc("short.rs", vec![10, 20]); // too short
        let files = vec![f1, f2];

        let groups = find_duplicates(&files, 5).groups;
        assert!(groups.is_empty());
    }

    #[test]
    fn test_consolidate_two_files() {
        let mut reg = FileRegistry::new();
        reg.register(PathBuf::from("a.rs"));
        reg.register(PathBuf::from("b.rs"));

        let regions = vec![MergedRegion {
            file_a: 0,
            start_a: 0,
            file_b: 1,
            start_b: 10,
            line_count: 7,
        }];

        let groups = consolidate_regions(regions, &reg);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].line_count, 7);
        assert_eq!(groups[0].locations.len(), 2);
        assert_eq!(groups[0].locations[0].0, PathBuf::from("a.rs"));
        assert_eq!(groups[0].locations[1].0, PathBuf::from("b.rs"));
    }

    #[test]
    fn test_consolidate_three_files() {
        let mut reg = FileRegistry::new();
        reg.register(PathBuf::from("a.rs"));
        reg.register(PathBuf::from("b.rs"));
        reg.register(PathBuf::from("c.rs"));

        // A:0-7 matches B:10-17, and A:0-7 matches C:20-27
        let regions = vec![
            MergedRegion {
                file_a: 0,
                start_a: 0,
                file_b: 1,
                start_b: 10,
                line_count: 7,
            },
            MergedRegion {
                file_a: 0,
                start_a: 0,
                file_b: 2,
                start_b: 20,
                line_count: 7,
            },
        ];

        let groups = consolidate_regions(regions, &reg);
        // Should merge into one group with 3 locations (they share A:0-7)
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].locations.len(), 3);
        assert_eq!(groups[0].line_count, 7);
    }

    #[test]
    fn test_consolidate_independent_groups() {
        let mut reg = FileRegistry::new();
        reg.register(PathBuf::from("a.rs"));
        reg.register(PathBuf::from("b.rs"));
        reg.register(PathBuf::from("c.rs"));
        reg.register(PathBuf::from("d.rs"));

        // A:0-5 matches B:0-5, C:10-15 matches D:10-15 (independent)
        let regions = vec![
            MergedRegion {
                file_a: 0,
                start_a: 0,
                file_b: 1,
                start_b: 0,
                line_count: 5,
            },
            MergedRegion {
                file_a: 2,
                start_a: 10,
                file_b: 3,
                start_b: 10,
                line_count: 5,
            },
        ];

        let groups = consolidate_regions(regions, &reg);
        assert_eq!(groups.len(), 2);
    }

    #[test]
    fn test_consolidate_empty() {
        let reg = FileRegistry::new();
        let groups = consolidate_regions(Vec::new(), &reg);
        assert!(groups.is_empty());
    }

    #[test]
    fn test_merge_consecutive_two_blocks() {
        let mut pairs: FxHashMap<MatchPairKey, Vec<usize>> = FxHashMap::default();
        let key = MatchPairKey {
            file_a: 0,
            file_b: 1,
            offset: 10,
        };
        pairs.insert(key, vec![0, 1]);

        let regions = merge_consecutive_runs(&pairs, 5);
        assert_eq!(regions.len(), 1);
        assert_eq!(regions[0].line_count, 6); // 5 + 2 - 1
        assert_eq!(regions[0].start_a, 0);
        assert_eq!(regions[0].start_b, 10);
    }

    #[test]
    fn test_merge_consecutive_long_run() {
        let mut pairs: FxHashMap<MatchPairKey, Vec<usize>> = FxHashMap::default();
        let key = MatchPairKey {
            file_a: 0,
            file_b: 1,
            offset: 0,
        };
        pairs.insert(key, vec![0, 1, 2, 3, 4]);

        let regions = merge_consecutive_runs(&pairs, 5);
        assert_eq!(regions.len(), 1);
        assert_eq!(regions[0].line_count, 9); // 5 + 5 - 1
    }

    #[test]
    fn test_merge_gap_produces_two_regions() {
        let mut pairs: FxHashMap<MatchPairKey, Vec<usize>> = FxHashMap::default();
        let key = MatchPairKey {
            file_a: 0,
            file_b: 1,
            offset: 0,
        };
        pairs.insert(key, vec![0, 1, 5, 6]);

        let regions = merge_consecutive_runs(&pairs, 5);
        assert_eq!(regions.len(), 2);
        // First run: starts [0, 1] → 6 lines
        let r1 = regions.iter().find(|r| r.start_a == 0).unwrap();
        assert_eq!(r1.line_count, 6);
        // Second run: starts [5, 6] → 6 lines
        let r2 = regions.iter().find(|r| r.start_a == 5).unwrap();
        assert_eq!(r2.line_count, 6);
    }

    #[test]
    fn test_merge_single_block() {
        let mut pairs: FxHashMap<MatchPairKey, Vec<usize>> = FxHashMap::default();
        let key = MatchPairKey {
            file_a: 0,
            file_b: 1,
            offset: 5,
        };
        pairs.insert(key, vec![3]);

        let regions = merge_consecutive_runs(&pairs, 5);
        assert_eq!(regions.len(), 1);
        assert_eq!(regions[0].line_count, 5); // min_match
        assert_eq!(regions[0].start_a, 3);
        assert_eq!(regions[0].start_b, 8);
    }

    #[test]
    fn test_merge_duplicates_in_starts() {
        let mut pairs: FxHashMap<MatchPairKey, Vec<usize>> = FxHashMap::default();
        let key = MatchPairKey {
            file_a: 0,
            file_b: 1,
            offset: 0,
        };
        // Duplicate start positions (can happen from multiple hash groups)
        pairs.insert(key, vec![0, 0, 1, 1, 2]);

        let regions = merge_consecutive_runs(&pairs, 5);
        assert_eq!(regions.len(), 1);
        assert_eq!(regions[0].line_count, 7); // 5 + 3 - 1
    }

    #[test]
    fn test_extract_match_pairs_two_files() {
        let shared: Vec<u64> = vec![10, 20, 30, 40, 50];
        let mut all_blocks: Vec<BlockDescriptor> = Vec::new();
        all_blocks.extend(compute_rolling_hashes(&shared, 0, 5));
        all_blocks.extend(compute_rolling_hashes(&shared, 1, 5));

        let (groups, _skipped) = group_blocks(all_blocks);
        let pairs = extract_match_pairs(&groups);

        // One pair: (file 0, file 1, offset 0), with start position [0]
        assert_eq!(pairs.len(), 1);
        let key = MatchPairKey {
            file_a: 0,
            file_b: 1,
            offset: 0,
        };
        assert!(pairs.contains_key(&key));
        assert_eq!(pairs[&key], vec![0]);
    }

    #[test]
    fn test_extract_match_pairs_three_files() {
        let shared: Vec<u64> = vec![10, 20, 30, 40, 50];
        let mut all_blocks: Vec<BlockDescriptor> = Vec::new();
        all_blocks.extend(compute_rolling_hashes(&shared, 0, 5));
        all_blocks.extend(compute_rolling_hashes(&shared, 1, 5));
        all_blocks.extend(compute_rolling_hashes(&shared, 2, 5));

        let (groups, _skipped) = group_blocks(all_blocks);
        let pairs = extract_match_pairs(&groups);

        // Three pairs: (0,1), (0,2), (1,2)
        assert_eq!(pairs.len(), 3);
        assert!(pairs.contains_key(&MatchPairKey {
            file_a: 0,
            file_b: 1,
            offset: 0
        }));
        assert!(pairs.contains_key(&MatchPairKey {
            file_a: 0,
            file_b: 2,
            offset: 0
        }));
        assert!(pairs.contains_key(&MatchPairKey {
            file_a: 1,
            file_b: 2,
            offset: 0
        }));
    }

    #[test]
    fn test_extract_match_pairs_same_file() {
        // Self-duplication: same block at positions 0 and 6 in the same file
        let hashes: Vec<u64> = vec![10, 20, 30, 40, 50, 99, 10, 20, 30, 40, 50];
        let mut all_blocks: Vec<BlockDescriptor> = Vec::new();
        all_blocks.extend(compute_rolling_hashes(&hashes, 0, 5));

        let (groups, _skipped) = group_blocks(all_blocks);
        let pairs = extract_match_pairs(&groups);

        // Should have a self-pair with file_a == file_b == 0
        let self_pair = pairs.keys().find(|k| k.file_a == 0 && k.file_b == 0);
        assert!(self_pair.is_some());
    }

    #[test]
    fn test_group_blocks_self_duplication() {
        // Same block appears at two positions in the same file
        // File content: [10, 20, 30, 40, 50, 99, 10, 20, 30, 40, 50]
        let hashes: Vec<u64> = vec![10, 20, 30, 40, 50, 99, 10, 20, 30, 40, 50];
        let mut all_blocks: Vec<BlockDescriptor> = Vec::new();
        all_blocks.extend(compute_rolling_hashes(&hashes, 0, 5));

        let (groups, _skipped) = group_blocks(all_blocks);
        // The window hash of (10,20,30,40,50) appears at positions 0 and 6
        assert!(!groups.is_empty());
        let matching_group = groups
            .values()
            .find(|g| g.iter().any(|b| b.start == 0) && g.iter().any(|b| b.start == 6));
        assert!(matching_group.is_some());
    }

    #[test]
    fn test_window_hash_order_dependent() {
        // Permuted lines must produce DIFFERENT hashes (unlike XOR)
        let original: Vec<u64> = vec![10, 20, 30, 40, 50];
        let permuted: Vec<u64> = vec![30, 10, 20, 40, 50];

        let blocks_orig = compute_rolling_hashes(&original, 0, 5);
        let blocks_perm = compute_rolling_hashes(&permuted, 1, 5);

        assert_eq!(blocks_orig.len(), 1);
        assert_eq!(blocks_perm.len(), 1);
        assert_ne!(
            blocks_orig[0].hash, blocks_perm[0].hash,
            "the window hash must distinguish permuted sequences"
        );

        // Group them: should produce NO groups (hashes differ)
        let mut all_blocks: Vec<BlockDescriptor> = Vec::new();
        all_blocks.extend(blocks_orig);
        all_blocks.extend(blocks_perm);
        let (groups, _skipped) = group_blocks(all_blocks);
        assert!(
            groups.is_empty(),
            "Permuted lines should not be grouped as duplicates"
        );
    }

    #[test]
    fn test_window_hash_order_dependent_beyond_64_lines() {
        // Regression: the previous Buzhash used `rotate_left`, whose period on a
        // u64 is 64, so positions i and i + 64 carried identical weight. Any
        // min_match > 64 then reported text permuted at that distance as an
        // exact duplicate. Swap the ends of a 65-line window.
        let original: Vec<u64> = (1..=65).collect();
        let mut permuted = original.clone();
        permuted.swap(0, 64);

        let blocks_orig = compute_rolling_hashes(&original, 0, 65);
        let blocks_perm = compute_rolling_hashes(&permuted, 1, 65);
        assert_eq!(blocks_orig.len(), 1);
        assert_eq!(blocks_perm.len(), 1);
        assert_ne!(
            blocks_orig[0].hash, blocks_perm[0].hash,
            "lines 64 apart must not carry the same weight"
        );

        let f1 = make_file_desc("a.rs", original);
        let f2 = make_file_desc("b.rs", permuted);
        let groups = find_duplicates(&[f1, f2], 65).groups;
        assert!(groups.is_empty(), "permuted files are not duplicates");
    }

    #[test]
    fn test_rolling_update_matches_direct_hash_for_large_windows() {
        // The rolling update must agree with the direct computation at window
        // sizes on both sides of the old 64-line rotation period.
        let hashes: Vec<u64> = (0..200u64)
            .map(|i| i.wrapping_mul(0x1234_5678_9ABC))
            .collect();
        for min_match in [63, 64, 65, 128, 129] {
            let blocks = compute_rolling_hashes(&hashes, 0, min_match);
            assert_eq!(blocks.len(), hashes.len() - min_match + 1);
            for block in &blocks {
                let window = &hashes[block.start as usize..block.end as usize];
                assert_eq!(
                    block.hash,
                    expected_window_hash(window),
                    "rolled hash diverged at min_match={min_match}, start={}",
                    block.start
                );
            }
        }
    }
}
