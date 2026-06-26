use crate::bktree::BkTree;
use crate::model::{ImageRecord, Similarity};
use crate::similarity::{SimilarityConfig, compare_records};

#[derive(Debug)]
pub struct SimilarPair {
    pub left: usize,
    pub right: usize,
    pub similarity: Similarity,
}

#[derive(Debug)]
pub struct Analysis {
    pub groups: Vec<Vec<usize>>,
    pub pairs: Vec<SimilarPair>,
    pub comparisons: usize,
    pub possible_pairs: usize,
}

pub fn cluster_similar(records: &[ImageRecord], config: &SimilarityConfig) -> Analysis {
    let mut union_find = UnionFind::new(records.len());
    let mut tree = BkTree::default();
    let mut pairs = Vec::new();
    let mut comparisons = 0;

    for right in 0..records.len() {
        for left in tree.query(records[right].dhash, config.max_hamming_distance) {
            comparisons += 1;
            let similarity = compare_records(&records[left], &records[right]);
            if config.accepts(&similarity) {
                union_find.union(left, right);
                pairs.push(SimilarPair {
                    left,
                    right,
                    similarity,
                });
            }
        }
        tree.insert(records[right].dhash, right);
    }

    let mut buckets = std::collections::BTreeMap::<usize, Vec<usize>>::new();
    for index in 0..records.len() {
        buckets
            .entry(union_find.find(index))
            .or_default()
            .push(index);
    }
    let mut groups: Vec<_> = buckets
        .into_values()
        .filter(|group| group.len() > 1)
        .collect();
    groups.sort_by_key(|group| std::cmp::Reverse(group.len()));

    Analysis {
        groups,
        pairs,
        comparisons,
        possible_pairs: records
            .len()
            .saturating_mul(records.len().saturating_sub(1))
            / 2,
    }
}

#[derive(Debug)]
struct UnionFind {
    parent: Vec<usize>,
    rank: Vec<u8>,
}

impl UnionFind {
    fn new(size: usize) -> Self {
        Self {
            parent: (0..size).collect(),
            rank: vec![0; size],
        }
    }

    fn find(&mut self, item: usize) -> usize {
        if self.parent[item] != item {
            self.parent[item] = self.find(self.parent[item]);
        }
        self.parent[item]
    }

    fn union(&mut self, left: usize, right: usize) {
        let left_root = self.find(left);
        let right_root = self.find(right);
        if left_root == right_root {
            return;
        }

        match self.rank[left_root].cmp(&self.rank[right_root]) {
            std::cmp::Ordering::Less => self.parent[left_root] = right_root,
            std::cmp::Ordering::Greater => self.parent[right_root] = left_root,
            std::cmp::Ordering::Equal => {
                self.parent[right_root] = left_root;
                self.rank[left_root] += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn record(path: &str, hash: u64) -> ImageRecord {
        ImageRecord {
            path: PathBuf::from(path),
            file_size: 1,
            modified_secs: 0,
            width: 100,
            height: 100,
            dhash: hash,
            color_histogram: vec![0.25; 12],
        }
    }

    #[test]
    fn transitive_matches_form_one_group() {
        let records = vec![
            record("a.jpg", 0b0000),
            record("b.jpg", 0b0001),
            record("c.jpg", 0b0011),
        ];
        let analysis = cluster_similar(
            &records,
            &SimilarityConfig {
                max_hamming_distance: 1,
                min_score: 0.9,
            },
        );
        assert_eq!(analysis.groups, vec![vec![0, 1, 2]]);
    }
}
