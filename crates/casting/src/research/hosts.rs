/// A computer on the internet that Locutura may ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Host {
    /// Whose it is.
    pub name: &'static str,
    /// Its name on the internet.
    pub host: &'static str,
    /// What it is asked.
    pub purpose: &'static str,
    /// What it learns, besides the address of the connection.
    pub learns: &'static str,
}

pub(super) const VNDB: Host = Host {
    name: "The Visual Novel Database",
    host: "api.vndb.org",
    purpose: "who is in a visual novel, how they are, and whether it is voiced",
    learns: "the title you search for and the game you choose",
};

pub(super) const STEAM: Host = Host {
    name: "Steam",
    host: "store.steampowered.com",
    purpose: "which games have a title like yours, in every search, and whether one of them has voices",
    learns: "the title you search for and the game you choose",
};

/// Every host that research contacts, and only when somebody searches or looks up a game. The assistant is
/// not among them: its address is in the settings, and there is none until the player sets it. The reader
/// adds it when it tells whom it may contact.
pub const HOSTS: [Host; 2] = [VNDB, STEAM];
