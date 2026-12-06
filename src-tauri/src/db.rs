use rusqlite::{Connection, Result};
use std::path::Path;
use std::sync::Mutex;

pub struct DbState(pub Mutex<Connection>);

pub fn init_db_at_path(db_path: &Path) -> Result<Connection> {
    let conn = Connection::open(db_path)?;
    configure_and_migrate(&conn)?;
    Ok(conn)
}

#[cfg(test)]
pub fn init_in_memory_db() -> Result<Connection> {
    let conn = Connection::open_in_memory()?;
    configure_and_migrate(&conn)?;
    Ok(conn)
}

pub fn configure_and_migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA foreign_keys = ON;
        PRAGMA synchronous = NORMAL;
        PRAGMA busy_timeout = 5000;

        CREATE TABLE IF NOT EXISTS app_settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS payment_methods (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL UNIQUE,
            is_archived INTEGER NOT NULL DEFAULT 0,
            sort_order INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS periodic_rules (
            id TEXT PRIMARY KEY,
            amount_minor INTEGER NOT NULL,
            tx_type TEXT NOT NULL CHECK(tx_type IN ('ADDITION', 'SUBTRACTION')),
            times_per_day INTEGER NOT NULL CHECK(times_per_day >= 1),
            start_date TEXT NOT NULL,
            end_date TEXT,
            payment_method_id TEXT NOT NULL REFERENCES payment_methods(id),
            note TEXT NOT NULL DEFAULT '',
            is_active INTEGER NOT NULL DEFAULT 1,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS transactions (
            id TEXT PRIMARY KEY,
            amount_minor INTEGER NOT NULL,
            tx_type TEXT NOT NULL CHECK(tx_type IN ('ADDITION', 'SUBTRACTION')),
            payment_method_id TEXT NOT NULL REFERENCES payment_methods(id),
            note TEXT NOT NULL DEFAULT '',
            entry_date TEXT NOT NULL,
            created_at TEXT NOT NULL,
            rule_id TEXT REFERENCES periodic_rules(id) ON DELETE SET NULL
        );

        CREATE TABLE IF NOT EXISTS savings_targets (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            target_amount_minor INTEGER NOT NULL,
            check_interval TEXT NOT NULL CHECK(check_interval IN ('DAILY', 'WEEKLY', 'MONTHLY', 'CUSTOM_DATE')),
            check_day INTEGER,
            custom_check_date TEXT,
            last_checked_date TEXT,
            is_active INTEGER NOT NULL DEFAULT 1
        );

        CREATE INDEX IF NOT EXISTS idx_tx_entry_date ON transactions(entry_date);
        CREATE INDEX IF NOT EXISTS idx_tx_rule_id ON transactions(rule_id);
        ",
    )?;

    seed_defaults(conn)?;
    Ok(())
}

fn seed_defaults(conn: &Connection) -> Result<()> {
    let pm_count: i64 =
        conn.query_row("SELECT COUNT(*) FROM payment_methods", [], |r| r.get(0))?;
    if pm_count == 0 {
        conn.execute(
            "INSERT INTO payment_methods (id, name, is_archived, sort_order) VALUES (?1, ?2, 0, 1)",
            ["pm_cash", "Cash"],
        )?;
        conn.execute(
            "INSERT INTO payment_methods (id, name, is_archived, sort_order) VALUES (?1, ?2, 0, 2)",
            ["pm_upi", "UPI"],
        )?;
    }

    let settings_count: i64 =
        conn.query_row("SELECT COUNT(*) FROM app_settings", [], |r| r.get(0))?;
    if settings_count == 0 {
        conn.execute(
            "INSERT INTO app_settings (key, value) VALUES (?1, ?2)",
            ["currency_symbol", "₹"],
        )?;
    }

    Ok(())
}
