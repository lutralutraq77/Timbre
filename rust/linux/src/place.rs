//! Where Timbre keeps its things on this computer

use std::path::{Path, PathBuf};

/// The app before this one, in Electron, keeps its library in this folder under `~/.config`
const BEFORE: &str = "Musical";

/// A build to try things out has a name and a library of its own, so it can stand beside the real one
pub const TRIAL: bool = option_env!("TIMBRE_TRIAL").is_some();
pub const ID: &str = if TRIAL { "io.github.lutralutraq77.timbre.trial" } else { "io.github.lutralutraq77.timbre" };
pub const NAME: &str = if TRIAL { "Timbre (trial)" } else { "Timbre" };

pub struct Places {
    /// The library, and what must not be lost
    pub library: PathBuf,
    /// Covers, songs for playing offline and other things that can be made again
    pub scratch: PathBuf,
    /// The library of the app before this one. It is only ever read.
    pub before: PathBuf,
}

impl Places {
    /// `look_up` finds a variable of the environment
    pub fn find(look_up: impl Fn(&str) -> Option<PathBuf>) -> Result<Places, String> {
        // By the rules for these variables, one that is no whole path counts for nothing
        let look_up = |name: &str| look_up(name).filter(|path| path.is_absolute());
        let home = look_up("HOME");
        let place = |name: &str, usual: &str| look_up(name).or_else(|| Some(home.as_ref()?.join(usual))).ok_or("This user has no home folder.");
        let own = if TRIAL { "timbre-trial" } else { "timbre" };
        Ok(Places {
            library: place("XDG_DATA_HOME", ".local/share")?.join(own),
            scratch: place("XDG_CACHE_HOME", ".cache")?.join(own),
            before: place("XDG_CONFIG_HOME", ".config")?.join(BEFORE),
        })
    }
}

/// The folder of `rust/ui`'s screens. In the AppImage it is beside the program.
pub fn screens(program: &Path) -> PathBuf {
    match std::env::var_os("TIMBRE_SCREENS") {
        Some(folder) => folder.into(),
        None => program.parent().unwrap_or(Path::new("/")).join("../share/timbre/screens"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(known: &[(&str, &str)]) -> Result<Places, String> {
        Places::find(|name| known.iter().find(|(known, _)| *known == name).map(|(_, path)| path.into()))
    }

    #[test]
    fn everything_has_a_place_in_the_home_folder() {
        let places = find(&[("HOME", "/home/ada")]).unwrap();
        assert_eq!(places.library, Path::new("/home/ada/.local/share/timbre"));
        assert_eq!(places.scratch, Path::new("/home/ada/.cache/timbre"));
        assert_eq!(places.before, Path::new("/home/ada/.config/Musical"));
    }

    #[test]
    fn other_folders_can_be_chosen_but_only_whole_paths_count() {
        let places = find(&[("HOME", "/home/ada"), ("XDG_DATA_HOME", "/data"), ("XDG_CACHE_HOME", "cache")]).unwrap();
        assert_eq!((places.library, places.scratch), ("/data/timbre".into(), "/home/ada/.cache/timbre".into()));
        assert!(find(&[]).is_err());
    }
}
