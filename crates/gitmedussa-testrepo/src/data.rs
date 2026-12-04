//! Invented people and wording for the generated history. Addresses use reserved example domains.

/// A person who commits: display name, address, offset from UTC in minutes.
pub struct Person {
    pub name: &'static str,
    pub email: &'static str,
    pub offset: i32,
}

const fn p(name: &'static str, email: &'static str, offset: i32) -> Person {
    Person {
        name,
        email,
        offset,
    }
}

/// The first entries commit most often.
pub static PEOPLE: [Person; 34] = [
    p("Ines Marquardt", "ines.marquardt@example.de", 60),
    p("Tomás Villalba", "tvillalba@example.com.ar", -180),
    p("Hana Novotná", "hana@example.cz", 60),
    p("Kofi Mensah", "kofi.mensah@example.gh", 0),
    p("Selin Çakır", "selin.cakir@example.com.tr", 180),
    p("Ravi Subramanian", "ravi.s@example.in", 330),
    p("Freya Lindqvist", "freya@example.se", 60),
    p("Mei Tanaka", "mei.tanaka@example.jp", 540),
    p("Bruno Ferreira", "bruno.ferreira@example.pt", 0),
    p("Aoife Brennan", "aoife@example.ie", 0),
    p("Łukasz Dąbrowski", "ldabrowski@example.pl", 60),
    p("Noor Haddad", "noor.haddad@example.jo", 180),
    p("Eskil Rønning", "eskil@example.no", 60),
    p("Valentina Greco", "v.greco@example.it", 60),
    p("Chidi Okafor", "chidi.okafor@example.ng", 60),
    p("Jonas Weber", "jonas.weber@example.ch", 60),
    p("Mariam Khoury", "mariam@example.com", -300),
    p("Pavel Horák", "pavel.horak@example.sk", 60),
    p("Dara Nguyen", "dara.nguyen@example.vn", 420),
    p("Søren Madsen", "soren.madsen@example.dk", 60),
    p("Imani Wright", "imani@example.org", -360),
    p("Zeynep Arslan", "zarslan@example.com.tr", 180),
    p("Gustavo Peña", "gustavo.pena@example.cl", -240),
    p("Anneke de Vries", "anneke@example.nl", 60),
    p("Sakura Ito", "sakura.ito@example.jp", 540),
    p("Ludovic Moreau", "l.moreau@example.fr", 60),
    p("박서연", "seoyeon.park@example.kr", 540),
    p("Дмитрий Волков", "dmitry.volkov@example.ru", 180),
    p("王小明", "xiaoming.wang@example.cn", 480),
    p("Θεοδώρα Νικολάου", "theodora@example.gr", 120),
    p("Rhys Llewellyn", "rhys@example.wales", 0),
    p("jo", "jo.codes.2020@example.net", -420),
    p("Wei Ling Tan", "weiling.tan@example.sg", 480),
    p("ci-runner", "ci-runner@build.example.com", 0),
];

pub static ACTIONS: [&str; 26] = [
    "Add",
    "Fix",
    "Tweak",
    "Drop",
    "Rework",
    "Speed up",
    "Tidy",
    "Rename",
    "Move",
    "Document",
    "Handle",
    "Support",
    "Stop",
    "Extract",
    "Upgrade",
    "Allow",
    "Disable",
    "Guard against",
    "Log",
    "Validate",
    "Cache",
    "Restore",
    "Merge duplicate",
    "Reorder",
    "Split",
    "Inline",
];

pub static OBJECTS: [&str; 30] = [
    "the commit list scrolling",
    "lane colour assignment",
    "branch badge layout",
    "author avatars",
    "the preferences window",
    "fetch timeouts",
    "SSH agent lookup",
    "merge conflict markers",
    "stash entries",
    "log paging",
    "blame gutter",
    "the password prompt",
    "toolbar glyphs",
    "key bindings",
    "the light theme",
    "quick search",
    "interactive rebase",
    "tag dialog",
    "status line",
    "tab reordering",
    "partial staging",
    "commit message box",
    "inline diff highlighting",
    "branch filtering",
    "undo history",
    "right-click menus",
    "drag handles",
    "push progress",
    "the start page",
    "path escaping",
];

pub static QUALIFIERS: [&str; 10] = [
    " in an empty repository",
    " on Windows",
    " with a detached HEAD",
    " for very large histories",
    " after a rejected push",
    " when paths contain accents",
    " in the middle of a rebase",
    " on high-DPI screens",
    " while the index is locked",
    " when the network drops",
];

pub static TERSE: [&str; 8] = [
    "wip",
    "typo",
    "fixup",
    "ok",
    "Apply review feedback",
    "format",
    "Revert",
    "more tests",
];

pub static AREAS: [&str; 18] = [
    "graph", "diff", "blame", "stash", "rebase", "toolbar", "sidebar", "avatars", "search",
    "palette", "tabs", "history", "refs", "remote", "theme", "layout", "status", "hunks",
];

pub static KINDS: [&str; 8] = [
    "feat", "fix", "perf", "docs", "test", "build", "refactor", "style",
];

pub static TOPIC_PREFIXES: [&str; 6] = ["feature", "feature", "fix", "chore", "spike", "docs"];
