PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;
PRAGMA busy_timeout = 5000;
PRAGMA synchronous = NORMAL;
PRAGMA cache_size = -10000;

CREATE TABLE IF NOT EXISTS applications (
    id    INTEGER PRIMARY KEY AUTOINCREMENT,
    name  TEXT NOT NULL,
    status TEXT NOT NULL,
    body  TEXT NOT NULL,
    url   TEXT NOT NULL DEFAULT '',
    position TEXT NOT NULL,
    application_portal TEXT NOT NULL,
    company_name TEXT NOT NULL,
    company_website TEXT,
    b2b_salary TEXT,
    uop_salary TEXT,
    uz_salary  TEXT,
    tags TEXT,
    is_remote INTEGER,
    is_hybrid INTEGER,
    is_office INTEGER,
    rejected_at INTEGER,
    applied_at INTEGER,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
);

CREATE TABLE IF NOT EXISTS application_logs (
    id    INTEGER PRIMARY KEY AUTOINCREMENT,
    application_id INTEGER NOT NULL,
    action TEXT NOT NULL,
    detail TEXT,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),

    FOREIGN KEY(application_id) REFERENCES applications(id)
);
