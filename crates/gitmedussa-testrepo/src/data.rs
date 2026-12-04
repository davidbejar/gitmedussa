//! Fictional people and words for the generated history. Emails use reserved example domains.

/// Name, email, UTC offset in minutes.
pub const AUTHORS: [(&str, &str, i32); 36] = [
    ("Amara Diallo", "amara.diallo@example.com", 0),
    ("Björn Eklund", "bjorn.eklund@example.se", 60),
    ("Camille Laurent", "camille@example.fr", 60),
    ("Dariusz Kowalczyk", "dkowalczyk@example.pl", 60),
    ("Elif Şahin", "elif.sahin@example.com.tr", 180),
    ("Farid Karimi", "farid@example.ir", 210),
    ("Gwen Pritchard", "gwen.pritchard@example.co.uk", 0),
    ("Haruto Mori", "haruto.mori@example.jp", 540),
    ("Ingrid Åberg", "ingrid.aberg@example.no", 60),
    ("Joaquín Salas", "jsalas@example.es", 60),
    ("Katarzyna Wójcik", "kasia.wojcik@example.pl", 60),
    ("Leila Mansour", "leila@example.lb", 120),
    ("Mateus Barbosa", "mateus.barbosa@example.com.br", -180),
    ("Niamh Kelly", "niamh@example.ie", 0),
    ("Oluwaseun Adeyemi", "seun.adeyemi@example.ng", 60),
    ("Piotr Zieliński", "pzielinski@example.pl", 60),
    ("Quentin Roux", "quentin.roux@example.be", 60),
    ("Rosa Delgado", "rosa.delgado@example.mx", -360),
    ("Sven Hartmann", "sven@example.de", 60),
    ("Tatiana Orlova", "tatiana.orlova@example.ru", 180),
    ("Umberto Conti", "umberto.conti@example.it", 60),
    ("Vikram Iyer", "vikram.iyer@example.in", 330),
    ("Wanjiru Kamau", "wanjiru@example.ke", 180),
    ("Xin Yue Zhang", "xinyue.zhang@example.cn", 480),
    ("Yusuf Aydın", "yusuf.aydin@example.com.tr", 180),
    ("Zoë van Dijk", "zoe.vandijk@example.nl", 60),
    ("김민준", "minjun.kim@example.kr", 540),
    ("Αλέξανδρος Παππάς", "alex.pappas@example.gr", 120),
    ("Ольга Смирнова", "olga.smirnova@example.ru", 180),
    ("李 华", "li.hua@example.cn", 480),
    ("Anders O'Brien", "anders.obrien@example.com", -300),
    ("Marie-Claire Dupont", "mc.dupont@example.ca", -300),
    ("Dev Patel", "dev@example.com", -480),
    ("sam", "sam.dev.2019@example.org", -420),
    (
        "Nadia Rahman",
        "12345+nrahman@users.noreply.example.com",
        360,
    ),
    ("release-bot", "release-bot@ci.example.com", 0),
];

pub const VERBS: [&str; 24] = [
    "Add", "Fix", "Update", "Remove", "Refactor", "Improve", "Simplify", "Rename", "Move",
    "Document", "Handle", "Support", "Prevent", "Clean up", "Extract", "Bump", "Allow", "Disable",
    "Speed up", "Guard", "Log", "Validate", "Cache", "Restore",
];

pub const THINGS: [&str; 32] = [
    "the diff parser",
    "graph lane colours",
    "branch label layout",
    "avatar loading",
    "the settings dialog",
    "remote fetch timeouts",
    "SSH key handling",
    "conflict markers",
    "the stash list",
    "history pagination",
    "blame annotations",
    "the credential prompt",
    "toolbar icons",
    "keyboard shortcuts",
    "the dark theme",
    "the fuzzy finder",
    "rebase todo editing",
    "tag creation",
    "the status bar",
    "the tab strip",
    "hunk staging",
    "the message editor",
    "word-level diff",
    "the branch filter",
    "undo and redo",
    "the context menu",
    "drag and drop",
    "push progress",
    "the welcome screen",
    "config parsing",
    "path quoting",
    "the file watcher",
];

pub const CONTEXTS: [&str; 12] = [
    " when the repository is empty",
    " on Windows",
    " for detached HEAD",
    " in very large repositories",
    " after a failed push",
    " with non-ASCII paths",
    " during a rebase",
    " on high-DPI displays",
    " when the index is locked",
    " for octopus merges",
    " when offline",
    " after the window is resized",
];

pub const SHORT: [&str; 7] = [
    "wip",
    "Fix typo",
    "Fix tests",
    "Lint",
    "Oops",
    "Address review comments",
    "Formatting",
];

pub const ADJECTIVES: [&str; 16] = [
    "quick", "lazy", "shiny", "async", "faster", "safer", "better", "compact", "nested", "stable",
    "partial", "cached", "virtual", "native", "secure", "smooth",
];

pub const NOUNS: [&str; 20] = [
    "graph", "diff", "blame", "stash", "rebase", "toolbar", "sidebar", "avatar", "search",
    "palette", "tabs", "history", "merge", "remote", "theme", "layout", "status", "hunk",
    "settings", "watcher",
];

pub const BRANCH_PREFIXES: [&str; 5] = ["feature", "feature", "bugfix", "chore", "experiment"];
