use std::collections::BTreeMap;

#[derive(Debug, Default)]
pub struct BkTree {
    root: Option<Box<Node>>,
}

impl BkTree {
    pub fn insert(&mut self, hash: u64, index: usize) {
        match &mut self.root {
            Some(root) => root.insert(hash, index),
            None => {
                self.root = Some(Box::new(Node {
                    hash,
                    indexes: vec![index],
                    children: BTreeMap::new(),
                }));
            }
        }
    }

    pub fn query(&self, hash: u64, radius: u32) -> Vec<usize> {
        let mut matches = Vec::new();
        if let Some(root) = &self.root {
            root.query(hash, radius, &mut matches);
        }
        matches
    }
}

#[derive(Debug)]
struct Node {
    hash: u64,
    indexes: Vec<usize>,
    children: BTreeMap<u32, Box<Node>>,
}

impl Node {
    fn insert(&mut self, hash: u64, index: usize) {
        let distance = hamming_distance(self.hash, hash);
        if distance == 0 {
            self.indexes.push(index);
            return;
        }

        match self.children.get_mut(&distance) {
            Some(child) => child.insert(hash, index),
            None => {
                self.children.insert(
                    distance,
                    Box::new(Self {
                        hash,
                        indexes: vec![index],
                        children: BTreeMap::new(),
                    }),
                );
            }
        }
    }

    fn query(&self, hash: u64, radius: u32, matches: &mut Vec<usize>) {
        let distance = hamming_distance(self.hash, hash);
        if distance <= radius {
            matches.extend(self.indexes.iter().copied());
        }

        let lower = distance.saturating_sub(radius);
        let upper = distance.saturating_add(radius).min(64);
        for (_, child) in self.children.range(lower..=upper) {
            child.query(hash, radius, matches);
        }
    }
}

fn hamming_distance(left: u64, right: u64) -> u32 {
    (left ^ right).count_ones()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_returns_only_hashes_inside_radius() {
        let mut tree = BkTree::default();
        tree.insert(0b0000, 0);
        tree.insert(0b0001, 1);
        tree.insert(0b1111, 2);

        let mut matches = tree.query(0b0011, 1);
        matches.sort_unstable();
        assert_eq!(matches, vec![1]);
    }

    #[test]
    fn duplicate_hashes_keep_all_indexes() {
        let mut tree = BkTree::default();
        tree.insert(42, 3);
        tree.insert(42, 7);

        let mut matches = tree.query(42, 0);
        matches.sort_unstable();
        assert_eq!(matches, vec![3, 7]);
    }
}
