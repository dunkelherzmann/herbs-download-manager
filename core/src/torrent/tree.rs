//! A torrent's files as a tree (New Download for a torrent, and its Files tab), and the line under it.

use std::collections::BTreeMap;

/// One file of a torrent: its index in the torrent (what choosing files names), its path inside the torrent, its size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub index: usize,
    pub path: Vec<String>,
    pub size: u64,
}

/// A folder or a file of the tree. A folder's size is all of its files'; its `files` are the indexes under it, so
/// ticking a folder ticks them all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub name: String,
    pub size: u64,
    /// `Some(index)` for a file, `None` for a folder.
    pub file: Option<usize>,
    pub files: Vec<usize>,
    pub children: Vec<Node>,
}

/// The tree of `files`, folders first then files, each by name (case ignored), as file managers show them.
pub fn tree(files: &[File]) -> Vec<Node> {
    #[derive(Default)]
    struct Dir {
        dirs: BTreeMap<String, Dir>,
        files: Vec<File>,
    }
    let mut root = Dir::default();
    for f in files {
        let Some((name, folders)) = f.path.split_last() else { continue };
        let mut dir = &mut root;
        for folder in folders {
            dir = dir.dirs.entry(folder.clone()).or_default();
        }
        dir.files.push(File { index: f.index, path: vec![name.clone()], size: f.size });
    }
    fn nodes(dir: Dir) -> Vec<Node> {
        let mut folders: Vec<Node> = dir
            .dirs
            .into_iter()
            .map(|(name, d)| {
                let children = nodes(d);
                Node {
                    size: children.iter().map(|c| c.size).sum(),
                    files: children.iter().flat_map(|c| c.files.clone()).collect(),
                    name,
                    file: None,
                    children,
                }
            })
            .collect();
        let mut leaves: Vec<Node> = dir
            .files
            .into_iter()
            .map(|f| Node { name: f.path[0].clone(), size: f.size, file: Some(f.index), files: vec![f.index], children: vec![] })
            .collect();
        folders.sort_by_key(|n| n.name.to_lowercase());
        leaves.sort_by_key(|n| n.name.to_lowercase());
        folders.extend(leaves);
        folders
    }
    nodes(root)
}

/// The line under the tree: "12 of 14 files · 3.8 GB", the size being the chosen files'.
pub fn summary(files: &[File], chosen: &[usize]) -> String {
    let size: u64 = files.iter().filter(|f| chosen.contains(&f.index)).map(|f| f.size).sum();
    let count = files.iter().filter(|f| chosen.contains(&f.index)).count();
    crate::language::plural(
        "torrent.files",
        files.len() as u64,
        &[("chosen", &count.to_string()), ("size", &crate::format::bytes(size))],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(index: usize, path: &str, size: u64) -> File {
        File { index, path: path.split('/').map(String::from).collect(), size }
    }

    #[test]
    fn folders_come_first_and_add_up_their_files() {
        let files = [f(0, "b.txt", 5), f(1, "Sub/x.bin", 10), f(2, "Sub/Deeper/y.bin", 20), f(3, "a.txt", 1)];
        let t = tree(&files);
        let names: Vec<_> = t.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, ["Sub", "a.txt", "b.txt"]);
        assert_eq!(t[0].size, 30);
        assert_eq!(t[0].file, None);
        let mut under = t[0].files.clone();
        under.sort();
        assert_eq!(under, [1, 2]);
        assert_eq!(t[0].children[0].name, "Deeper");
        assert_eq!(t[2].file, Some(0));
    }

    #[test]
    fn the_summary_counts_the_chosen_files_only() {
        let files = [f(0, "a", 1_000_000), f(1, "b", 2_000_000), f(2, "c", 4_000_000)];
        assert_eq!(summary(&files, &[0, 2]), format!("2 of 3 files · {}", crate::format::bytes(5_000_000)));
        // One file reads "1 of 1 file", not "files" (Designer, PR #369).
        assert_eq!(summary(&files[..1], &[0]), format!("1 of 1 file · {}", crate::format::bytes(1_000_000)));
    }
}
