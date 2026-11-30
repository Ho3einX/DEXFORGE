pub struct Migration {
    pub version: u32,
    pub name: &'static str,
    pub sql: &'static str,
}

pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "initial_schema",
        sql: "
            CREATE TABLE settings (
                key TEXT PRIMARY KEY NOT NULL,
                value TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE job_history (
                id TEXT PRIMARY KEY NOT NULL,
                kind TEXT NOT NULL,
                title TEXT NOT NULL,
                state TEXT NOT NULL,
                message TEXT,
                error_code TEXT,
                error_message TEXT,
                created_at INTEGER NOT NULL,
                started_at INTEGER,
                finished_at INTEGER
            );
            CREATE INDEX job_history_finished_at ON job_history (finished_at DESC);
        ",
    },
    Migration {
        version: 2,
        name: "app_state",
        sql: "
            CREATE TABLE app_state (
                key TEXT PRIMARY KEY NOT NULL,
                value TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );
        ",
    },
    Migration {
        version: 3,
        name: "recent_projects",
        sql: "
            CREATE TABLE recent_projects (
                id TEXT PRIMARY KEY NOT NULL,
                name TEXT NOT NULL,
                package_name TEXT,
                project_dir TEXT NOT NULL,
                opened_at INTEGER NOT NULL
            );
            CREATE INDEX recent_projects_opened_at ON recent_projects (opened_at DESC);
        ",
    },
];
