use std::{
    fs, io,
    path::{Path, PathBuf},
};

use locutura_core::Profile;

use super::{StoreError, file_names, files, layout, limits};

const EXTENSION: &str = "toml";

/// Names of programs that say nothing about the game, and engines whose program is called the same in
/// every game.
#[rustfmt::skip]
const NAMES_OF_MANY: [&str; 26] = [
    "game", "launcher", "main", "player", "start",
    "advhd", "bgi", "cmvs32", "cmvs64", "electron", "java", "javaw", "krkr", "krkrz", "love", "malie", "mkxp",
    "nw", "onscripter", "python", "pythonw", "reallive", "renpy", "rpg_rt", "siglusengine", "tvpwin32",
];

/// Programs in which games are played, or seen from afar. They write their own name into the title of
/// their window, and their version or their kind behind the name of their file.
#[rustfmt::skip]
const HOSTS: [&str; 45] = [
    // Browsers, and the frame around programs from the shop of Windows.
    "applicationframehost", "brave", "chrome", "chromium", "epiphany", "firefox", "google-chrome", "librewolf",
    "msedge", "opera", "safari", "vivaldi",
    // Emulators.
    "azahar", "cemu", "citra", "desmume", "dolphin", "dosbox", "duckstation", "easyrpg", "emuhawk", "epsxe",
    "flashplayer", "flycast", "mame", "mednafen", "melonds", "mesen", "mgba", "pcsx2", "ppsspp", "retroarch",
    "rpcs3", "ryujinx", "scummvm", "snes9x", "visualboyadvance", "vita3k", "wine", "wine64", "xemu", "yuzu",
    // Screens of other computers.
    "moonlight", "parsec", "streaming_client",
];

/// The profiles on the disk, a file for each game.
#[derive(Debug, Clone)]
pub struct Profiles {
    folder: PathBuf,
}

/// All profiles that there are.
#[derive(Debug, Default)]
pub struct Shelf {
    /// Those that could be read, by title.
    pub profiles: Vec<Profile>,
    /// What is wrong with the others.
    pub broken: Vec<StoreError>,
}

impl Profiles {
    /// The profiles in that folder. It need not exist yet.
    pub fn in_folder(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// Every profile, and what is wrong with those that cannot be read.
    pub fn all(&self) -> Result<Shelf, StoreError> {
        let disk = |why| StoreError::Disk { doing: "read", file: self.folder.clone(), why };
        let entries = match fs::read_dir(&self.folder) {
            Ok(entries) => entries,
            Err(missing) if missing.kind() == io::ErrorKind::NotFound => return Ok(Shelf::default()),
            Err(why) => return Err(disk(why)),
        };
        let mut found = Shelf::default();
        for entry in entries {
            let file = entry.map_err(disk)?.path();
            let is_profile = file.extension().is_some_and(|extension| extension == EXTENSION);
            let Some(id) = file.file_stem().and_then(|id| id.to_str()).filter(|_| is_profile) else {
                continue;
            };
            match self.load(id) {
                Ok(profile) => found.profiles.push(profile),
                Err(broken) => found.broken.push(broken),
            }
        }
        found.profiles.sort_by(|a, b| (a.title.to_lowercase(), &a.id).cmp(&(b.title.to_lowercase(), &b.id)));
        Ok(found)
    }

    /// One of them.
    pub fn load(&self, id: &str) -> Result<Profile, StoreError> {
        match read(&self.file(id)?) {
            Err(StoreError::Disk { why, .. }) if why.kind() == io::ErrorKind::NotFound => {
                Err(StoreError::NoSuchProfile(id.to_owned()))
            }
            Err(other) => Err(other),
            Ok(profile) => Ok(Profile { id: id.to_owned(), ..profile }),
        }
    }

    /// Keeps a profile. One without an id is new and gets one, made from its title.
    pub fn save(&self, profile: &mut Profile) -> Result<(), StoreError> {
        limits::check(profile).map_err(StoreError::Nonsense)?;
        let text = layout::of_profile(profile).map_err(|why| StoreError::Nonsense(why.to_string()))?;
        if profile.id.is_empty() {
            profile.id = self.create(&file_names::from_title(&profile.title, "game"), &text)?;
            return Ok(());
        }
        match self.load(&profile.id) {
            Ok(_) | Err(StoreError::NoSuchProfile(_)) => files::replace(&self.file(&profile.id)?, &text),
            Err(broken) => Err(broken),
        }
    }

    /// Deletes one, even if it cannot be read.
    pub fn delete(&self, id: &str) -> Result<(), StoreError> {
        let file = self.file(id)?;
        fs::remove_file(&file).map_err(|why| match why.kind() {
            io::ErrorKind::NotFound => StoreError::NoSuchProfile(id.to_owned()),
            _ => StoreError::Disk { doing: "delete", file, why },
        })
    }

    /// The profile for a window: the one that knows its program, or else the one whose title stands in
    /// the title of the window. A program that plays many games counts only together with the title.
    /// Broken files are no obstacle; [`Profiles::all`] reports them.
    pub fn find(&self, program: &str, window: &str) -> Result<Option<Profile>, StoreError> {
        let program = without_extension(program);
        let is_host = is_host(&program);
        let shared = is_host || NAMES_OF_MANY.contains(&program.as_str());
        let (window, own_name) = (letters(window), letters(&program));
        let score = |profile: &Profile| {
            let knows_program = !program.is_empty()
                && profile.programs.iter().any(|known| without_extension(known) == program);
            let title = letters(&profile.title);
            // "Mozilla Firefox" stands in the title of every page, and "RetroArch" in that of every game.
            let says_only_where = is_host && title.contains(&own_name);
            let is_there = if says_only_where { window == title } else { window.contains(&title) };
            // One or two letters stand in many a title.
            let fits = if title.chars().count() > 2 && is_there { title.len() } else { 0 };
            let recognised = fits > 0 || (knows_program && !shared);
            recognised.then_some((knows_program, fits))
        };
        let found = self.all()?.profiles.into_iter().filter_map(|profile| Some((score(&profile)?, profile)));
        Ok(found.max_by_key(|(score, _)| *score).map(|(_, profile)| profile))
    }

    /// Takes over a file from somewhere else, under a name that is still free.
    pub fn import(&self, file: &Path) -> Result<Profile, StoreError> {
        let mut profile = Profile { id: String::new(), ..read(file)? };
        self.save(&mut profile)?;
        Ok(profile)
    }

    /// Copies a profile to a file of the player's choice, replacing what is there.
    pub fn export(&self, id: &str, to: &Path) -> Result<(), StoreError> {
        self.load(id)?;
        let text = files::read(&self.file(id)?, limits::LARGEST_FILE)?;
        fs::write(to, text).map_err(|why| StoreError::Disk { doing: "write", file: to.to_owned(), why })
    }

    fn create(&self, name: &str, text: &str) -> Result<String, StoreError> {
        let mut number = 1;
        loop {
            let id = file_names::numbered(name, number);
            if files::create(&self.file(&id)?, text)? {
                return Ok(id);
            }
            number += 1;
        }
    }

    /// The only place where an id becomes a path.
    fn file(&self, id: &str) -> Result<PathBuf, StoreError> {
        if !file_names::is_safe(id) {
            return Err(StoreError::BadName(id.to_owned()));
        }
        Ok(self.folder.join(format!("{id}.{EXTENSION}")))
    }
}

fn read(file: &Path) -> Result<Profile, StoreError> {
    let text = files::read(file, limits::LARGEST_FILE)?;
    let profile = super::parse(&text, file)?;
    let broken = |what| StoreError::Broken { file: file.to_owned(), what };
    limits::check(&profile).map_err(broken)?;
    Ok(profile)
}

fn is_host(program: &str) -> bool {
    let is_ending = |rest: &str| {
        !rest.starts_with(char::is_alphabetic) || rest.starts_with("x64") || rest.starts_with("windows")
    };
    HOSTS.iter().any(|host| program.strip_prefix(host).is_some_and(is_ending))
}

fn without_extension(program: &str) -> String {
    let program = program.to_lowercase();
    program.strip_suffix(".exe").map(ToOwned::to_owned).unwrap_or(program)
}

/// Titles are written with all sorts of dashes, spaces and signs. Only the letters count.
fn letters(title: &str) -> String {
    title.chars().filter(|letter| letter.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}
