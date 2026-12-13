# gitMedussa

gitMedussa is a fast, read-only Git history viewer for Apple Silicon Macs and Windows PCs, free
and open source. It draws every branch of a repository on one graph, is designed and measured on
100,000 commits, changes nothing in your repositories and works beside your terminal; this version
cannot commit, stage, check out, fetch, pull or push yet.

[Download](https://github.com/davidbejar/gitmedussa/releases){ .md-button .md-button--primary }
[Start with the tour](guide/tour.md){ .md-button }

<!-- picture: overview | The main window at 1440 x 900 points, built from the 0.5.1 source, on the invented demo repository: three repository tabs; the branches panel open with Local folders and a tick on the checked-out branch; the graph with crossing coloured lanes, branch and tag labels and initials avatars; the Uncommitted changes row with its snake head at the top; nothing selected, so the details panel is the thin Details strip; the start of the status-bar path redacted | alt: The gitMedussa window: three repository tabs at the top, the branches panel on the left, and in the middle a commit graph with coloured lanes, branch and tag labels and the initials of each author, under an Uncommitted changes row marked by a small snake head | caption: An invented demo repository, with two more open as tabs. -->

These pages document version 0.5.1. Start where your question is.

<div class="grid cards" markdown>

-   **I want to use it**

    ---

    A tour of the window, how to install, and every feature, shortcut and limit.

    [User guide](guide/tour.md)

-   **I want to know how it works**

    ---

    How the application is put together: its threads, how it runs Git, the graph layout and its
    use of memory, with diagrams and the records of its design decisions.

    [Architecture](architecture/overview.md)

-   **I want to check the speed figures**

    ---

    How speed and memory are measured, against which limits, on a test repository of 100,000
    commits, and every result.

    [Performance](performance/overview.md)

-   **I want to know how it is built with AI agents**

    ---

    One person, the maintainer, directs a team of AI coding agents under written rules: the rules,
    the roles, the reviews, and the report of every iteration.

    [Method](method/overview.md)

-   **I want to know what it does with my data**

    ---

    What the application reads, writes and sends, its threat model, and how releases are built.

    [Security](security/data-handling.md)

-   **I want to build it or change it**

    ---

    Building from source, the tests, checking your work as the continuous integration does, and
    how a release is made.

    [Development](development/build.md)

</div>

The source is on [GitHub](https://github.com/davidbejar/gitmedussa).
