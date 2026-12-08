# sora-storage

Durable browser state via `rusqlite` (bundled SQLite): browsing history,
cookies and bookmarks.

SQL lives with migrations in this crate; callers use typed repositories, never
raw SQL.