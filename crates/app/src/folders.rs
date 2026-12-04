//! The folders of the library's tracks, for the library's folder filter.

use clubcraft_core::Track;
use std::collections::{BTreeMap, HashMap};
use std::path::{Component, Path, PathBuf};

/// A folder offered in the folder filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub path: PathBuf,
    /// The shortest end of the path that tells it apart from the other listed folders.
    pub name: String,
    /// Listed folders above it, for indenting.
    pub depth: usize,
    /// Tracks in it and its subfolders.
    pub tracks: usize,
}

#[derive(Default)]
struct Node {
    tracks: usize,
    /// Tracks directly in the folder.
    direct: usize,
    subfolders: usize,
}

/// The folders that narrow the library down, parents before their subfolders. A folder that
/// would show the same tracks as another entry is left out: one with no tracks of its own and a
/// single subfolder (the path from the drive down to the music, like `/Users/me/Music`), and
/// one with every track (the same as "All folders"). Drive roots are never listed.
pub fn folders(tracks: &[Track]) -> Vec<Folder> {
    let mut nodes: BTreeMap<PathBuf, Node> = BTreeMap::new();
    for t in tracks {
        let mut direct = true;
        let mut below_is_new = false;
        let mut dir = t.path.parent();
        while let Some(d) = dir.filter(|d| !d.as_os_str().is_empty()) {
            let is_new = !nodes.contains_key(d);
            let node = nodes.entry(d.to_path_buf()).or_default();
            node.tracks += 1;
            node.direct += usize::from(direct);
            node.subfolders += usize::from(below_is_new);
            direct = false;
            below_is_new = is_new;
            dir = d.parent();
        }
    }
    // PathBuf orders component by component, so each folder is followed by its subfolders.
    let listed: Vec<(&PathBuf, usize)> = nodes
        .iter()
        .filter(|(path, n)| path.parent().is_some() && n.tracks < tracks.len() && (n.direct > 0 || n.subfolders != 1))
        .map(|(path, n)| (path, n.tracks))
        .collect();
    let names = short_names(listed.iter().map(|(p, _)| p.as_path()));
    let mut open: Vec<&Path> = Vec::new();
    listed
        .iter()
        .zip(names)
        .map(|(&(path, tracks), name)| {
            while open.last().is_some_and(|parent| !path.starts_with(parent)) {
                open.pop();
            }
            let depth = open.len();
            open.push(path.as_path());
            Folder { path: path.clone(), name, depth, tracks }
        })
        .collect()
}

/// For each path, its last components: one, or as many as it takes to differ from the others
/// (`Music/House` and `USB/House`).
fn short_names<'a>(paths: impl Iterator<Item = &'a Path>) -> Vec<String> {
    let parts: Vec<Vec<String>> = paths
        .map(|p| {
            p.components()
                .filter_map(|c| match c {
                    Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                    _ => None,
                })
                .collect()
        })
        .collect();
    let mut len = vec![1; parts.len()];
    let name = |i: usize, n: usize| parts[i][parts[i].len().saturating_sub(n)..].join(std::path::MAIN_SEPARATOR_STR);
    loop {
        let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, &n) in len.iter().enumerate() {
            by_name.entry(name(i, n)).or_default().push(i);
        }
        let mut longer = false;
        for same in by_name.values().filter(|same| same.len() > 1) {
            for &i in same {
                if len[i] < parts[i].len() {
                    len[i] += 1;
                    longer = true;
                }
            }
        }
        if !longer {
            break;
        }
    }
    len.iter().enumerate().map(|(i, &n)| name(i, n)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracks(paths: &[&str]) -> Vec<Track> {
        paths.iter().map(|p| Track { path: p.into(), ..Default::default() }).collect()
    }

    fn listed(paths: &[&str]) -> Vec<(String, String, usize, usize)> {
        let sep = std::path::MAIN_SEPARATOR_STR;
        folders(&tracks(paths)).into_iter().map(|f| (f.path.to_string_lossy().replace(sep, "/"), f.name.replace(sep, "/"), f.depth, f.tracks)).collect()
    }

    fn row(path: &str, name: &str, depth: usize, tracks: usize) -> (String, String, usize, usize) {
        (path.to_string(), name.to_string(), depth, tracks)
    }

    #[test]
    fn leaves_out_the_folder_holding_everything() {
        assert_eq!(
            listed(&["/music/House/One.mp3", "/music/Techno/Two.mp3"]),
            vec![row("/music/House", "House", 0, 1), row("/music/Techno", "Techno", 0, 1)]
        );
    }

    #[test]
    fn lists_parent_folders_above_their_subfolders() {
        assert_eq!(
            listed(&["/music/House/2023/One.mp3", "/music/House/2024/Two.mp3", "/music/Techno/Three.mp3"]),
            vec![
                row("/music/House", "House", 0, 2),
                row("/music/House/2023", "2023", 1, 1),
                row("/music/House/2024", "2024", 1, 1),
                row("/music/Techno", "Techno", 0, 1),
            ]
        );
    }

    #[test]
    fn skips_the_path_down_to_the_music_on_each_drive() {
        assert_eq!(
            listed(&[
                "/Users/x/Music/House/2023/One.mp3",
                "/Users/x/Music/House/2024/Two.mp3",
                "/Volumes/USB/House/Three.mp3",
                "/Volumes/USB/Techno/Four.mp3",
            ]),
            vec![
                row("/Users/x/Music/House", "Music/House", 0, 2),
                row("/Users/x/Music/House/2023", "2023", 1, 1),
                row("/Users/x/Music/House/2024", "2024", 1, 1),
                row("/Volumes/USB", "USB", 0, 2),
                row("/Volumes/USB/House", "USB/House", 1, 1),
                row("/Volumes/USB/Techno", "Techno", 1, 1),
            ]
        );
    }

    #[test]
    fn a_library_in_one_folder_lists_nothing() {
        assert!(listed(&["/music/House/One.mp3", "/music/House/Two.mp3"]).is_empty());
        assert!(listed(&[]).is_empty());
    }

    #[test]
    fn a_folder_with_tracks_of_its_own_and_one_subfolder_is_kept() {
        assert_eq!(
            listed(&["/music/House/One.mp3", "/music/House/Deep/Two.mp3", "/music/Techno/Three.mp3"]),
            vec![
                row("/music/House", "House", 0, 2),
                row("/music/House/Deep", "Deep", 1, 1),
                row("/music/Techno", "Techno", 0, 1),
            ]
        );
    }
}
