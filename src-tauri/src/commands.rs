use chrono::{Datelike, NaiveDate, Utc};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use tauri::State;
use uuid::Uuid;

use crate::db::DbState;
use crate::models::{
    AppSetting, BackupPayload, CreatePeriodicRuleInput, CreateTransactionInput,
    DeletePaymentMethodResult, PaymentMethod, PeriodicRule, SavingsTarget, TotalsSummary,
    Transaction, UpdatePeriodicRuleInput, UpsertSavingsTargetInput, YearDaySummary,
};

fn parse_date(date_str: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(date_str, "%Y-%m-%d")
        .map_err(|e| format!("Invalid date '{}': {}", date_str, e))
}

fn validate_tx_type(tx_type: &str) -> Result<(), String> {
    if tx_type != "ADDITION" && tx_type != "SUBTRACTION" {
        return Err(format!(
            "Invalid transaction type '{}'. Must be ADDITION or SUBTRACTION.",
            tx_type
        ));
    }
    Ok(())
}

fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    let next_month_first = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    next_month_first
        .and_then(|d| d.pred_opt())
        .map(|d| d.day())
        .unwrap_or(28)
}

pub fn resolve_monthly_check_date(year: i32, month: u32, check_day: i64) -> Result<NaiveDate, String> {
    if !(1..=12).contains(&month) {
        return Err(format!("Invalid month: {}", month));
    }
    let clamped_req = check_day.clamp(1, 31) as u32;
    let max_day = days_in_month(year, month);
    let effective_day = clamped_req.min(max_day);
    NaiveDate::from_ymd_opt(year, month, effective_day)
        .ok_or_else(|| format!("Failed to resolve date for {}-{}-{}", year, month, effective_day))
}

pub fn is_savings_check_due(target: &SavingsTarget, today: NaiveDate) -> Result<bool, String> {
    if !target.is_active {
        return Ok(false);
    }
    let today_str = today.format("%Y-%m-%d").to_string();
    if target.last_checked_date.as_deref() == Some(today_str.as_str()) {
        return Ok(false);
    }

    match target.check_interval.as_str() {
        "DAILY" => Ok(true),
        "WEEKLY" => {
            let iso_day = today.weekday().number_from_monday() as i64;
            Ok(iso_day == target.check_day.unwrap_or(1).clamp(1, 7))
        }
        "MONTHLY" => {
            let scheduled = resolve_monthly_check_date(
                today.year(),
                today.month(),
                target.check_day.unwrap_or(1),
            )?;
            Ok(today == scheduled)
        }
        "CUSTOM_DATE" => Ok(target.custom_check_date.as_deref() == Some(today_str.as_str())),
        other => Err(format!("Unsupported check_interval: {}", other)),
    }
}

// ============================================================================
// Core DB operations (pure Connection functions, shared by IPC & unit tests)
// ============================================================================

pub fn create_payment_method_db(conn: &Connection, name: &str) -> Result<PaymentMethod, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Payment method name cannot be empty".to_string());
    }

    let existing: Option<PaymentMethod> = conn
        .query_row(
            "SELECT id, name, is_archived, sort_order
             FROM payment_methods
             WHERE LOWER(name) = LOWER(?1)
             LIMIT 1",
            params![trimmed],
            |row| {
                Ok(PaymentMethod {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    is_archived: row.get::<_, i64>(2)? != 0,
                    sort_order: row.get(3)?,
                })
            },
        )
        .optional()
        .map_err(|e| e.to_string())?;

    if let Some(mut pm) = existing {
        if pm.is_archived {
            conn.execute(
                "UPDATE payment_methods SET is_archived = 0, name = ?1 WHERE id = ?2",
                params![trimmed, pm.id],
            )
            .map_err(|e| e.to_string())?;
            pm.name = trimmed.to_string();
            pm.is_archived = false;
            return Ok(pm);
        }
        return Err(format!("Payment method '{}' already exists", pm.name));
    }

    let max_order: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(sort_order), 0) FROM payment_methods",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;

    let pm = PaymentMethod {
        id: format!("pm_{}", Uuid::new_v4().simple()),
        name: trimmed.to_string(),
        is_archived: false,
        sort_order: max_order + 1,
    };

    conn.execute(
        "INSERT INTO payment_methods (id, name, is_archived, sort_order) VALUES (?1, ?2, 0, ?3)",
        params![pm.id, pm.name, pm.sort_order],
    )
    .map_err(|e| e.to_string())?;

    Ok(pm)
}

pub fn update_payment_method_db(
    conn: &Connection,
    id: &str,
    name: &str,
    is_archived: bool,
) -> Result<(), String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Payment method name cannot be empty".to_string());
    }

    let currently_archived: bool = conn
        .query_row(
            "SELECT is_archived FROM payment_methods WHERE id = ?1",
            params![id],
            |row| Ok(row.get::<_, i64>(0)? != 0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Payment method not found".to_string())?;

    if !currently_archived && is_archived {
        let active_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM payment_methods WHERE is_archived = 0",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if active_count <= 1 {
            return Err("Cannot archive the last remaining active payment method".to_string());
        }
    }

    let dup_exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM payment_methods WHERE LOWER(name) = LOWER(?1) AND id != ?2)",
            params![trimmed, id],
            |r| r.get::<_, i64>(0).map(|v| v != 0),
        )
        .map_err(|e| e.to_string())?;

    if dup_exists {
        return Err(format!("Payment method '{}' already exists", trimmed));
    }

    conn.execute(
        "UPDATE payment_methods SET name = ?1, is_archived = ?2 WHERE id = ?3",
        params![trimmed, is_archived as i64, id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn delete_payment_method_db(
    conn: &Connection,
    id: &str,
) -> Result<DeletePaymentMethodResult, String> {
    let row: Option<(String, bool)> = conn
        .query_row(
            "SELECT name, is_archived FROM payment_methods WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0)),
        )
        .optional()
        .map_err(|e| e.to_string())?;

    let (name, is_archived) = row.ok_or_else(|| "Payment method not found".to_string())?;

    if !is_archived {
        let active_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM payment_methods WHERE is_archived = 0",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if active_count <= 1 {
            return Err(
                "Cannot delete the last remaining active payment method. At least one active mode is required.".to_string(),
            );
        }
    }

    let ref_count: i64 = conn
        .query_row(
            "SELECT
                (SELECT COUNT(*) FROM transactions WHERE payment_method_id = ?1) +
                (SELECT COUNT(*) FROM periodic_rules WHERE payment_method_id = ?1)",
            params![id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;

    if ref_count == 0 {
        conn.execute("DELETE FROM payment_methods WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(DeletePaymentMethodResult {
            id: id.to_string(),
            name,
            action: "DELETED".to_string(),
        })
    } else {
        conn.execute(
            "UPDATE payment_methods SET is_archived = 1 WHERE id = ?1",
            params![id],
        )
        .map_err(|e| e.to_string())?;
        Ok(DeletePaymentMethodResult {
            id: id.to_string(),
            name,
            action: "ARCHIVED".to_string(),
        })
    }
}

pub fn add_transaction_db(
    conn: &Connection,
    input: CreateTransactionInput,
) -> Result<Transaction, String> {
    if input.amount_minor <= 0 {
        return Err("Amount must be greater than zero".to_string());
    }
    validate_tx_type(&input.tx_type)?;
    parse_date(&input.entry_date)?;

    let pm_exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM payment_methods WHERE id = ?1)",
            params![input.payment_method_id],
            |r| r.get::<_, i64>(0).map(|v| v != 0),
        )
        .map_err(|e| e.to_string())?;

    if !pm_exists {
        return Err("Selected payment method does not exist".to_string());
    }

    let tx = Transaction {
        id: Uuid::new_v4().to_string(),
        amount_minor: input.amount_minor,
        tx_type: input.tx_type,
        payment_method_id: input.payment_method_id,
        note: input.note,
        entry_date: input.entry_date,
        created_at: now_iso(),
        rule_id: None,
    };

    conn.execute(
        "INSERT INTO transactions
         (id, amount_minor, tx_type, payment_method_id, note, entry_date, created_at, rule_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL)",
        params![
            tx.id,
            tx.amount_minor,
            tx.tx_type,
            tx.payment_method_id,
            tx.note,
            tx.entry_date,
            tx.created_at,
        ],
    )
    .map_err(|e| e.to_string())?;

    Ok(tx)
}

pub fn delete_transaction_db(conn: &Connection, id: &str) -> Result<(), String> {
    let changed = conn
        .execute("DELETE FROM transactions WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("Transaction not found".to_string());
    }
    Ok(())
}

pub fn get_day_transactions_db(
    conn: &Connection,
    entry_date: &str,
) -> Result<Vec<Transaction>, String> {
    parse_date(entry_date)?;
    let mut stmt = conn
        .prepare(
            "SELECT id, amount_minor, tx_type, payment_method_id, note, entry_date, created_at, rule_id
             FROM transactions
             WHERE entry_date = ?1
             ORDER BY created_at DESC",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map(params![entry_date], |row| {
            Ok(Transaction {
                id: row.get(0)?,
                amount_minor: row.get(1)?,
                tx_type: row.get(2)?,
                payment_method_id: row.get(3)?,
                note: row.get(4)?,
                entry_date: row.get(5)?,
                created_at: row.get(6)?,
                rule_id: row.get(7)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    Ok(rows)
}

pub fn get_totals_summary_db(conn: &Connection) -> Result<TotalsSummary, String> {
    conn.query_row(
        "SELECT
            COALESCE(SUM(CASE WHEN tx_type = 'ADDITION' THEN amount_minor ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN tx_type = 'SUBTRACTION' THEN amount_minor ELSE 0 END), 0)
         FROM transactions",
        [],
        |row| {
            let add: i64 = row.get(0)?;
            let sub: i64 = row.get(1)?;
            Ok(TotalsSummary {
                total_add_minor: add,
                total_sub_minor: sub,
                net_balance_minor: add - sub,
            })
        },
    )
    .map_err(|e| e.to_string())
}

pub fn sync_periodic_rules_db(conn: &mut Connection, today_local: &str) -> Result<usize, String> {
    let today = parse_date(today_local)?;
    let mut stmt = conn
        .prepare(
            "SELECT id, amount_minor, tx_type, times_per_day, start_date, end_date,
                    payment_method_id, note, is_active, created_at
             FROM periodic_rules
             WHERE is_active = 1",
        )
        .map_err(|e| e.to_string())?;

    let rules = stmt
        .query_map([], |row| {
            Ok(PeriodicRule {
                id: row.get(0)?,
                amount_minor: row.get(1)?,
                tx_type: row.get(2)?,
                times_per_day: row.get(3)?,
                start_date: row.get(4)?,
                end_date: row.get(5)?,
                payment_method_id: row.get(6)?,
                note: row.get(7)?,
                is_active: row.get::<_, i64>(8)? != 0,
                created_at: row.get(9)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    drop(stmt);

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let mut inserted_count = 0usize;
    let created_at = now_iso();

    {
        let mut insert_stmt = tx
            .prepare(
                "INSERT OR IGNORE INTO transactions
                 (id, amount_minor, tx_type, payment_method_id, note, entry_date, created_at, rule_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )
            .map_err(|e| e.to_string())?;

        for rule in &rules {
            let start = parse_date(&rule.start_date)?;
            let end = match &rule.end_date {
                Some(ed) if !ed.trim().is_empty() => parse_date(ed.trim())?.min(today),
                _ => today,
            };

            if start > end {
                continue;
            }

            let mut current = start;
            while current <= end {
                let date_str = current.format("%Y-%m-%d").to_string();
                for slot in 1..=rule.times_per_day {
                    let det_id = format!("rule:{}:{}:{}", rule.id, date_str, slot);
                    let changed = insert_stmt
                        .execute(params![
                            det_id,
                            rule.amount_minor,
                            rule.tx_type,
                            rule.payment_method_id,
                            rule.note,
                            date_str,
                            created_at,
                            rule.id,
                        ])
                        .map_err(|e| e.to_string())?;
                    inserted_count += changed;
                }
                match current.succ_opt() {
                    Some(next) => current = next,
                    None => break,
                }
            }
        }
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(inserted_count)
}

pub fn create_periodic_rule_db(
    conn: &mut Connection,
    input: CreatePeriodicRuleInput,
    today_local: &str,
) -> Result<PeriodicRule, String> {
    if input.amount_minor <= 0 {
        return Err("Amount must be greater than zero".to_string());
    }
    validate_tx_type(&input.tx_type)?;
    if input.times_per_day < 1 {
        return Err("Times per day must be at least 1".to_string());
    }
    let start = parse_date(&input.start_date)?;
    let clean_end = input
        .end_date
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if let Some(ref ed) = clean_end {
        let end = parse_date(ed)?;
        if end < start {
            return Err("End date cannot be earlier than start date".to_string());
        }
    }
    parse_date(today_local)?;

    let pm_exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM payment_methods WHERE id = ?1)",
            params![input.payment_method_id],
            |r| r.get::<_, i64>(0).map(|v| v != 0),
        )
        .map_err(|e| e.to_string())?;

    if !pm_exists {
        return Err("Selected payment method does not exist".to_string());
    }

    let rule = PeriodicRule {
        id: Uuid::new_v4().to_string(),
        amount_minor: input.amount_minor,
        tx_type: input.tx_type,
        times_per_day: input.times_per_day,
        start_date: input.start_date,
        end_date: clean_end,
        payment_method_id: input.payment_method_id,
        note: input.note,
        is_active: true,
        created_at: now_iso(),
    };

    conn.execute(
        "INSERT INTO periodic_rules
         (id, amount_minor, tx_type, times_per_day, start_date, end_date, payment_method_id, note, is_active, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, ?9)",
        params![
            rule.id,
            rule.amount_minor,
            rule.tx_type,
            rule.times_per_day,
            rule.start_date,
            rule.end_date,
            rule.payment_method_id,
            rule.note,
            rule.created_at,
        ],
    )
    .map_err(|e| e.to_string())?;

    sync_periodic_rules_db(conn, today_local)?;
    Ok(rule)
}

pub fn update_periodic_rule_db(
    conn: &mut Connection,
    input: UpdatePeriodicRuleInput,
    today_local: &str,
) -> Result<(), String> {
    if input.amount_minor <= 0 {
        return Err("Amount must be greater than zero".to_string());
    }
    validate_tx_type(&input.tx_type)?;
    if input.times_per_day < 1 {
        return Err("Times per day must be at least 1".to_string());
    }
    let start = parse_date(&input.start_date)?;
    let clean_end = input
        .end_date
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if let Some(ref ed) = clean_end {
        let end = parse_date(ed)?;
        if end < start {
            return Err("End date cannot be earlier than start date".to_string());
        }
    }
    parse_date(today_local)?;

    let changed = conn
        .execute(
            "UPDATE periodic_rules
             SET amount_minor = ?1, tx_type = ?2, times_per_day = ?3, start_date = ?4,
                 end_date = ?5, payment_method_id = ?6, note = ?7, is_active = ?8
             WHERE id = ?9",
            params![
                input.amount_minor,
                input.tx_type,
                input.times_per_day,
                input.start_date,
                clean_end,
                input.payment_method_id,
                input.note,
                input.is_active as i64,
                input.id,
            ],
        )
        .map_err(|e| e.to_string())?;

    if changed == 0 {
        return Err("Periodic rule not found".to_string());
    }

    if input.is_active {
        sync_periodic_rules_db(conn, today_local)?;
    }
    Ok(())
}

pub fn delete_periodic_rule_db(
    conn: &mut Connection,
    id: &str,
    keep_logged_entries: bool,
) -> Result<(), String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    if !keep_logged_entries {
        tx.execute("DELETE FROM transactions WHERE rule_id = ?1", params![id])
            .map_err(|e| e.to_string())?;
    }
    let changed = tx
        .execute("DELETE FROM periodic_rules WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("Periodic rule not found".to_string());
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn upsert_savings_target_db(
    conn: &Connection,
    input: UpsertSavingsTargetInput,
) -> Result<SavingsTarget, String> {
    let trimmed_name = input.name.trim();
    if trimmed_name.is_empty() {
        return Err("Target name cannot be empty".to_string());
    }
    if input.target_amount_minor <= 0 {
        return Err("Target amount must be greater than zero".to_string());
    }

    match input.check_interval.as_str() {
        "DAILY" => {}
        "WEEKLY" => {
            let day = input.check_day.unwrap_or(0);
            if !(1..=7).contains(&day) {
                return Err("Weekly check day must be between 1 and 7".to_string());
            }
        }
        "MONTHLY" => {
            let day = input.check_day.unwrap_or(0);
            if !(1..=31).contains(&day) {
                return Err("Monthly check day must be between 1 and 31".to_string());
            }
        }
        "CUSTOM_DATE" => {
            let cd = input
                .custom_check_date
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Custom check date is required".to_string())?;
            parse_date(cd)?;
        }
        other => return Err(format!("Invalid check interval: {}", other)),
    }

    let clean_custom_date = input
        .custom_check_date
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let id = input
        .id
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "savings_primary".to_string());

    conn.execute(
        "INSERT INTO savings_targets
         (id, name, target_amount_minor, check_interval, check_day, custom_check_date, last_checked_date, is_active)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7)
         ON CONFLICT(id) DO UPDATE SET
            name = excluded.name,
            target_amount_minor = excluded.target_amount_minor,
            check_interval = excluded.check_interval,
            check_day = excluded.check_day,
            custom_check_date = excluded.custom_check_date,
            is_active = excluded.is_active",
        params![
            id,
            trimmed_name,
            input.target_amount_minor,
            input.check_interval,
            input.check_day,
            clean_custom_date,
            input.is_active as i64,
        ],
    )
    .map_err(|e| e.to_string())?;

    conn.query_row(
        "SELECT id, name, target_amount_minor, check_interval, check_day, custom_check_date, last_checked_date, is_active
         FROM savings_targets WHERE id = ?1",
        params![id],
        |row| {
            Ok(SavingsTarget {
                id: row.get(0)?,
                name: row.get(1)?,
                target_amount_minor: row.get(2)?,
                check_interval: row.get(3)?,
                check_day: row.get(4)?,
                custom_check_date: row.get(5)?,
                last_checked_date: row.get(6)?,
                is_active: row.get::<_, i64>(7)? != 0,
            })
        },
    )
    .map_err(|e| e.to_string())
}

pub fn get_year_calendar_db(conn: &Connection, year: i32) -> Result<Vec<YearDaySummary>, String> {
    let prefix = format!("{:04}-%", year);
    let mut stmt = conn
        .prepare(
            "SELECT
                entry_date,
                COALESCE(SUM(CASE WHEN tx_type = 'ADDITION' THEN amount_minor ELSE 0 END), 0) AS total_add_minor,
                COALESCE(SUM(CASE WHEN tx_type = 'SUBTRACTION' THEN amount_minor ELSE 0 END), 0) AS total_sub_minor,
                COUNT(*) AS tx_count
             FROM transactions
             WHERE entry_date LIKE ?1
             GROUP BY entry_date
             ORDER BY entry_date ASC",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map(params![prefix], |row| {
            Ok(YearDaySummary {
                entry_date: row.get(0)?,
                total_add_minor: row.get(1)?,
                total_sub_minor: row.get(2)?,
                tx_count: row.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    Ok(rows)
}

pub fn export_backup_json_db(conn: &Connection) -> Result<String, String> {
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");

    let settings = {
        let mut stmt = conn
            .prepare("SELECT key, value FROM app_settings ORDER BY key ASC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(AppSetting {
                    key: row.get(0)?,
                    value: row.get(1)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        rows
    };

    let payment_methods = {
        let mut stmt = conn
            .prepare("SELECT id, name, is_archived, sort_order FROM payment_methods ORDER BY sort_order ASC, name ASC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(PaymentMethod {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    is_archived: row.get::<_, i64>(2)? != 0,
                    sort_order: row.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        rows
    };

    let periodic_rules = {
        let mut stmt = conn
            .prepare(
                "SELECT id, amount_minor, tx_type, times_per_day, start_date, end_date,
                        payment_method_id, note, is_active, created_at
                 FROM periodic_rules ORDER BY created_at ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(PeriodicRule {
                    id: row.get(0)?,
                    amount_minor: row.get(1)?,
                    tx_type: row.get(2)?,
                    times_per_day: row.get(3)?,
                    start_date: row.get(4)?,
                    end_date: row.get(5)?,
                    payment_method_id: row.get(6)?,
                    note: row.get(7)?,
                    is_active: row.get::<_, i64>(8)? != 0,
                    created_at: row.get(9)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        rows
    };

    let transactions = {
        let mut stmt = conn
            .prepare(
                "SELECT id, amount_minor, tx_type, payment_method_id, note, entry_date, created_at, rule_id
                 FROM transactions ORDER BY entry_date ASC, created_at ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Transaction {
                    id: row.get(0)?,
                    amount_minor: row.get(1)?,
                    tx_type: row.get(2)?,
                    payment_method_id: row.get(3)?,
                    note: row.get(4)?,
                    entry_date: row.get(5)?,
                    created_at: row.get(6)?,
                    rule_id: row.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        rows
    };

    let savings_targets = {
        let mut stmt = conn
            .prepare(
                "SELECT id, name, target_amount_minor, check_interval, check_day, custom_check_date, last_checked_date, is_active
                 FROM savings_targets ORDER BY name ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(SavingsTarget {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    target_amount_minor: row.get(2)?,
                    check_interval: row.get(3)?,
                    check_day: row.get(4)?,
                    custom_check_date: row.get(5)?,
                    last_checked_date: row.get(6)?,
                    is_active: row.get::<_, i64>(7)? != 0,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        rows
    };

    let payload = BackupPayload {
        schema_version: 1,
        exported_at: now_iso(),
        settings,
        payment_methods,
        periodic_rules,
        transactions,
        savings_targets,
    };

    serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())
}

pub fn import_backup_json_db(conn: &mut Connection, json_str: &str) -> Result<(), String> {
    if json_str.trim().is_empty() {
        return Err("Backup file is empty".to_string());
    }

    let payload: BackupPayload =
        serde_json::from_str(json_str).map_err(|e| format!("Invalid backup JSON: {}", e))?;

    if payload.schema_version != 1 {
        return Err(format!(
            "Unsupported backup schema_version: {}",
            payload.schema_version
        ));
    }

    if !payload.payment_methods.iter().any(|pm| !pm.is_archived) {
        return Err("Backup must contain at least one active payment method".to_string());
    }

    for rule in &payload.periodic_rules {
        validate_tx_type(&rule.tx_type)?;
        if rule.amount_minor <= 0 || rule.times_per_day < 1 {
            return Err(format!("Invalid periodic rule '{}' in backup", rule.id));
        }
        parse_date(&rule.start_date)?;
        if let Some(ref ed) = rule.end_date {
            if !ed.trim().is_empty() {
                parse_date(ed)?;
            }
        }
    }

    for item in &payload.transactions {
        validate_tx_type(&item.tx_type)?;
        if item.amount_minor <= 0 {
            return Err(format!("Invalid transaction amount in '{}'", item.id));
        }
        parse_date(&item.entry_date)?;
    }

    for target in &payload.savings_targets {
        if target.target_amount_minor <= 0 {
            return Err(format!("Invalid savings target amount in '{}'", target.id));
        }
        if let Some(ref ccd) = target.custom_check_date {
            if !ccd.trim().is_empty() {
                parse_date(ccd)?;
            }
        }
        if let Some(ref lcd) = target.last_checked_date {
            if !lcd.trim().is_empty() {
                parse_date(lcd)?;
            }
        }
    }

    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;

    tx.execute_batch(
        "
        DELETE FROM transactions;
        DELETE FROM periodic_rules;
        DELETE FROM savings_targets;
        DELETE FROM payment_methods;
        DELETE FROM app_settings;
        ",
    )
    .map_err(|e| e.to_string())?;

    for s in &payload.settings {
        tx.execute(
            "INSERT INTO app_settings (key, value) VALUES (?1, ?2)",
            params![s.key, s.value],
        )
        .map_err(|e| e.to_string())?;
    }

    for pm in &payload.payment_methods {
        tx.execute(
            "INSERT INTO payment_methods (id, name, is_archived, sort_order) VALUES (?1, ?2, ?3, ?4)",
            params![pm.id, pm.name, pm.is_archived as i64, pm.sort_order],
        )
        .map_err(|e| e.to_string())?;
    }

    for rule in &payload.periodic_rules {
        tx.execute(
            "INSERT INTO periodic_rules
             (id, amount_minor, tx_type, times_per_day, start_date, end_date, payment_method_id, note, is_active, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                rule.id,
                rule.amount_minor,
                rule.tx_type,
                rule.times_per_day,
                rule.start_date,
                rule.end_date,
                rule.payment_method_id,
                rule.note,
                rule.is_active as i64,
                rule.created_at,
            ],
        )
        .map_err(|e| e.to_string())?;
    }

    for item in &payload.transactions {
        tx.execute(
            "INSERT INTO transactions
             (id, amount_minor, tx_type, payment_method_id, note, entry_date, created_at, rule_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                item.id,
                item.amount_minor,
                item.tx_type,
                item.payment_method_id,
                item.note,
                item.entry_date,
                item.created_at,
                item.rule_id,
            ],
        )
        .map_err(|e| e.to_string())?;
    }

    for target in &payload.savings_targets {
        tx.execute(
            "INSERT INTO savings_targets
             (id, name, target_amount_minor, check_interval, check_day, custom_check_date, last_checked_date, is_active)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                target.id,
                target.name,
                target.target_amount_minor,
                target.check_interval,
                target.check_day,
                target.custom_check_date,
                target.last_checked_date,
                target.is_active as i64,
            ],
        )
        .map_err(|e| e.to_string())?;
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

// ============================================================================
// Tauri IPC Commands
// ============================================================================

#[tauri::command]
pub fn get_settings(state: State<'_, DbState>) -> Result<Vec<AppSetting>, String> {
    let conn = state.0.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("SELECT key, value FROM app_settings ORDER BY key ASC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok(AppSetting {
                key: row.get(0)?,
                value: row.get(1)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

#[tauri::command]
pub fn set_setting(state: State<'_, DbState>, key: String, value: String) -> Result<(), String> {
    let conn = state.0.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn get_payment_methods(state: State<'_, DbState>) -> Result<Vec<PaymentMethod>, String> {
    let conn = state.0.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("SELECT id, name, is_archived, sort_order FROM payment_methods ORDER BY sort_order ASC, name ASC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok(PaymentMethod {
                id: row.get(0)?,
                name: row.get(1)?,
                is_archived: row.get::<_, i64>(2)? != 0,
                sort_order: row.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

#[tauri::command]
pub fn create_payment_method(
    state: State<'_, DbState>,
    name: String,
) -> Result<PaymentMethod, String> {
    let conn = state.0.lock().map_err(|e| e.to_string())?;
    create_payment_method_db(&conn, &name)
}

#[tauri::command]
pub fn update_payment_method(
    state: State<'_, DbState>,
    id: String,
    name: String,
    is_archived: bool,
) -> Result<(), String> {
    let conn = state.0.lock().map_err(|e| e.to_string())?;
    update_payment_method_db(&conn, &id, &name, is_archived)
}

#[tauri::command]
pub fn delete_payment_method(
    state: State<'_, DbState>,
    id: String,
) -> Result<DeletePaymentMethodResult, String> {
    let conn = state.0.lock().map_err(|e| e.to_string())?;
    delete_payment_method_db(&conn, &id)
}

#[tauri::command]
pub fn add_transaction(
    state: State<'_, DbState>,
    input: CreateTransactionInput,
) -> Result<Transaction, String> {
    let conn = state.0.lock().map_err(|e| e.to_string())?;
    add_transaction_db(&conn, input)
}

#[tauri::command]
pub fn delete_transaction(state: State<'_, DbState>, id: String) -> Result<(), String> {
    let conn = state.0.lock().map_err(|e| e.to_string())?;
    delete_transaction_db(&conn, &id)
}

#[tauri::command]
pub fn get_day_transactions(
    state: State<'_, DbState>,
    entry_date: String,
) -> Result<Vec<Transaction>, String> {
    let conn = state.0.lock().map_err(|e| e.to_string())?;
    get_day_transactions_db(&conn, &entry_date)
}

#[tauri::command]
pub fn get_totals_summary(state: State<'_, DbState>) -> Result<TotalsSummary, String> {
    let conn = state.0.lock().map_err(|e| e.to_string())?;
    get_totals_summary_db(&conn)
}

#[tauri::command]
pub fn get_year_calendar(
    state: State<'_, DbState>,
    year: i32,
) -> Result<Vec<YearDaySummary>, String> {
    let conn = state.0.lock().map_err(|e| e.to_string())?;
    get_year_calendar_db(&conn, year)
}

#[tauri::command]
pub fn sync_periodic_rules(
    state: State<'_, DbState>,
    today_local: String,
) -> Result<usize, String> {
    let mut conn = state.0.lock().map_err(|e| e.to_string())?;
    sync_periodic_rules_db(&mut conn, &today_local)
}

#[tauri::command]
pub fn get_periodic_rules(state: State<'_, DbState>) -> Result<Vec<PeriodicRule>, String> {
    let conn = state.0.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT id, amount_minor, tx_type, times_per_day, start_date, end_date,
                    payment_method_id, note, is_active, created_at
             FROM periodic_rules
             ORDER BY created_at DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok(PeriodicRule {
                id: row.get(0)?,
                amount_minor: row.get(1)?,
                tx_type: row.get(2)?,
                times_per_day: row.get(3)?,
                start_date: row.get(4)?,
                end_date: row.get(5)?,
                payment_method_id: row.get(6)?,
                note: row.get(7)?,
                is_active: row.get::<_, i64>(8)? != 0,
                created_at: row.get(9)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

#[tauri::command]
pub fn create_periodic_rule(
    state: State<'_, DbState>,
    input: CreatePeriodicRuleInput,
    today_local: String,
) -> Result<PeriodicRule, String> {
    let mut conn = state.0.lock().map_err(|e| e.to_string())?;
    create_periodic_rule_db(&mut conn, input, &today_local)
}

#[tauri::command]
pub fn update_periodic_rule(
    state: State<'_, DbState>,
    input: UpdatePeriodicRuleInput,
    today_local: String,
) -> Result<(), String> {
    let mut conn = state.0.lock().map_err(|e| e.to_string())?;
    update_periodic_rule_db(&mut conn, input, &today_local)
}

#[tauri::command]
pub fn delete_periodic_rule(
    state: State<'_, DbState>,
    id: String,
    keep_logged_entries: bool,
) -> Result<(), String> {
    let mut conn = state.0.lock().map_err(|e| e.to_string())?;
    delete_periodic_rule_db(&mut conn, &id, keep_logged_entries)
}

#[tauri::command]
pub fn get_savings_target(state: State<'_, DbState>) -> Result<Option<SavingsTarget>, String> {
    let conn = state.0.lock().map_err(|e| e.to_string())?;
    conn.query_row(
        "SELECT id, name, target_amount_minor, check_interval, check_day, custom_check_date, last_checked_date, is_active
         FROM savings_targets
         WHERE is_active = 1
         LIMIT 1",
        [],
        |row| {
            Ok(SavingsTarget {
                id: row.get(0)?,
                name: row.get(1)?,
                target_amount_minor: row.get(2)?,
                check_interval: row.get(3)?,
                check_day: row.get(4)?,
                custom_check_date: row.get(5)?,
                last_checked_date: row.get(6)?,
                is_active: row.get::<_, i64>(7)? != 0,
            })
        },
    )
    .optional()
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn upsert_savings_target(
    state: State<'_, DbState>,
    input: UpsertSavingsTargetInput,
) -> Result<SavingsTarget, String> {
    let conn = state.0.lock().map_err(|e| e.to_string())?;
    upsert_savings_target_db(&conn, input)
}

#[tauri::command]
pub fn mark_savings_checked(
    state: State<'_, DbState>,
    id: String,
    today_local: String,
) -> Result<(), String> {
    parse_date(&today_local)?;
    let conn = state.0.lock().map_err(|e| e.to_string())?;
    let changed = conn
        .execute(
            "UPDATE savings_targets SET last_checked_date = ?1 WHERE id = ?2",
            params![today_local, id],
        )
        .map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("Savings target not found".to_string());
    }
    Ok(())
}

#[tauri::command]
pub fn is_savings_target_due(
    state: State<'_, DbState>,
    today_local: String,
) -> Result<bool, String> {
    let today = parse_date(&today_local)?;
    let conn = state.0.lock().map_err(|e| e.to_string())?;
    let target: Option<SavingsTarget> = conn
        .query_row(
            "SELECT id, name, target_amount_minor, check_interval, check_day, custom_check_date, last_checked_date, is_active
             FROM savings_targets
             WHERE is_active = 1
             LIMIT 1",
            [],
            |row| {
                Ok(SavingsTarget {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    target_amount_minor: row.get(2)?,
                    check_interval: row.get(3)?,
                    check_day: row.get(4)?,
                    custom_check_date: row.get(5)?,
                    last_checked_date: row.get(6)?,
                    is_active: row.get::<_, i64>(7)? != 0,
                })
            },
        )
        .optional()
        .map_err(|e| e.to_string())?;

    match target {
        Some(t) => is_savings_check_due(&t, today),
        None => Ok(false),
    }
}

#[tauri::command]
pub fn export_backup_json(state: State<'_, DbState>) -> Result<String, String> {
    let conn = state.0.lock().map_err(|e| e.to_string())?;
    export_backup_json_db(&conn)
}

#[tauri::command]
pub fn import_backup_json(state: State<'_, DbState>, json_str: String) -> Result<(), String> {
    let mut conn = state.0.lock().map_err(|e| e.to_string())?;
    import_backup_json_db(&mut conn, &json_str)
}

// ============================================================================
// Unit & Integration Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::init_in_memory_db;

    #[test]
    fn test_add_subtract_and_delete_transactions() {
        let conn = init_in_memory_db().unwrap();

        let add = add_transaction_db(
            &conn,
            CreateTransactionInput {
                amount_minor: 10050,
                tx_type: "ADDITION".to_string(),
                payment_method_id: "pm_cash".to_string(),
                note: "Freelance payout'; DROP TABLE transactions; --".to_string(),
                entry_date: "2026-05-10".to_string(),
            },
        )
        .unwrap();

        let sub = add_transaction_db(
            &conn,
            CreateTransactionInput {
                amount_minor: 1999,
                tx_type: "SUBTRACTION".to_string(),
                payment_method_id: "pm_upi".to_string(),
                note: "Coffee ☕".to_string(),
                entry_date: "2026-05-10".to_string(),
            },
        )
        .unwrap();

        // Reject invalid amount & type
        assert!(add_transaction_db(
            &conn,
            CreateTransactionInput {
                amount_minor: 0,
                tx_type: "ADDITION".to_string(),
                payment_method_id: "pm_cash".to_string(),
                note: "".to_string(),
                entry_date: "2026-05-10".to_string(),
            },
        )
        .is_err());

        assert!(add_transaction_db(
            &conn,
            CreateTransactionInput {
                amount_minor: 100,
                tx_type: "TRANSFER".to_string(),
                payment_method_id: "pm_cash".to_string(),
                note: "".to_string(),
                entry_date: "2026-05-10".to_string(),
            },
        )
        .is_err());

        let summary = get_totals_summary_db(&conn).unwrap();
        assert_eq!(summary.total_add_minor, 10050);
        assert_eq!(summary.total_sub_minor, 1999);
        assert_eq!(summary.net_balance_minor, 8051);

        let day_rows = get_day_transactions_db(&conn, "2026-05-10").unwrap();
        assert_eq!(day_rows.len(), 2);

        delete_transaction_db(&conn, &sub.id).unwrap();
        let after_del = get_totals_summary_db(&conn).unwrap();
        assert_eq!(after_del.net_balance_minor, 10050);
        assert_eq!(add.amount_minor, 10050);
    }

    #[test]
    fn test_periodic_rules_ongoing_future_idempotency_and_delete() {
        let mut conn = init_in_memory_db().unwrap();

        // Ongoing rule (end_date = Some("") -> normalized to None) starting 2 days ago
        let rule = create_periodic_rule_db(
            &mut conn,
            CreatePeriodicRuleInput {
                amount_minor: 5000,
                tx_type: "SUBTRACTION".to_string(),
                times_per_day: 3,
                start_date: "2026-01-01".to_string(),
                end_date: Some("".to_string()),
                payment_method_id: "pm_upi".to_string(),
                note: "Chai".to_string(),
            },
            "2026-01-03",
        )
        .unwrap();
        assert!(rule.end_date.is_none());

        // 3 days * 3 slots = 9 entries
        let count_1: i64 = conn
            .query_row("SELECT COUNT(*) FROM transactions", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count_1, 9);

        // Idempotency: running sync 5 more times inserts 0 new rows
        for _ in 0..5 {
            assert_eq!(sync_periodic_rules_db(&mut conn, "2026-01-03").unwrap(), 0);
        }

        // Future rule should NOT insert transactions before start_date
        let _future_rule = create_periodic_rule_db(
            &mut conn,
            CreatePeriodicRuleInput {
                amount_minor: 1000,
                tx_type: "SUBTRACTION".to_string(),
                times_per_day: 1,
                start_date: "2026-01-10".to_string(),
                end_date: None,
                payment_method_id: "pm_cash".to_string(),
                note: "Future".to_string(),
            },
            "2026-01-03",
        )
        .unwrap();

        let count_2: i64 = conn
            .query_row("SELECT COUNT(*) FROM transactions", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count_2, 9);

        // Invalid date range: end_date < start_date must fail
        assert!(create_periodic_rule_db(
            &mut conn,
            CreatePeriodicRuleInput {
                amount_minor: 1000,
                tx_type: "SUBTRACTION".to_string(),
                times_per_day: 1,
                start_date: "2026-02-10".to_string(),
                end_date: Some("2026-02-05".to_string()),
                payment_method_id: "pm_cash".to_string(),
                note: "Bad".to_string(),
            },
            "2026-02-10",
        )
        .is_err());

        // Delete rule keeping logged entries -> sets rule_id = NULL, preserves 9 rows
        delete_periodic_rule_db(&mut conn, &rule.id, true).unwrap();
        let remaining: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM transactions WHERE rule_id IS NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(remaining, 9);
    }

    #[test]
    fn test_payment_method_lifecycle_delete_archive_reactivate_and_last_guard() {
        let conn = init_in_memory_db().unwrap();

        // Duplicate check (case-insensitive)
        assert!(create_payment_method_db(&conn, "  upi ").is_err());

        // Create unused custom mode and hard-delete it
        let card = create_payment_method_db(&conn, "Credit Card").unwrap();
        let del_unused = delete_payment_method_db(&conn, &card.id).unwrap();
        assert_eq!(del_unused.action, "DELETED");

        let card_still_there: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM payment_methods WHERE id = ?1",
                params![card.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(card_still_there, 0);

        // Create referenced custom mode and delete -> must soft archive!
        let wallet = create_payment_method_db(&conn, "Paytm Wallet").unwrap();
        add_transaction_db(
            &conn,
            CreateTransactionInput {
                amount_minor: 2500,
                tx_type: "SUBTRACTION".to_string(),
                payment_method_id: wallet.id.clone(),
                note: "Snack".to_string(),
                entry_date: "2026-03-01".to_string(),
            },
        )
        .unwrap();

        let del_used = delete_payment_method_db(&conn, &wallet.id).unwrap();
        assert_eq!(del_used.action, "ARCHIVED");

        let is_arch: bool = conn
            .query_row(
                "SELECT is_archived FROM payment_methods WHERE id = ?1",
                params![wallet.id],
                |r| Ok(r.get::<_, i64>(0)? != 0),
            )
            .unwrap();
        assert!(is_arch);

        // Re-adding archived mode name reactivates it cleanly!
        let reactivated = create_payment_method_db(&conn, "paytm wallet").unwrap();
        assert_eq!(reactivated.id, wallet.id);
        assert!(!reactivated.is_archived);

        // Guard against deleting the final active mode
        delete_payment_method_db(&conn, &wallet.id).unwrap(); // archived (Cash & UPI active)
        delete_payment_method_db(&conn, "pm_upi").unwrap(); // deleted (Cash active)
        assert!(delete_payment_method_db(&conn, "pm_cash").is_err());
    }

    #[test]
    fn test_savings_check_month_end_clamping() {
        // Non-leap Feb 2026: day 31 clamps to Feb 28
        let feb_2026 = resolve_monthly_check_date(2026, 2, 31).unwrap();
        assert_eq!(feb_2026, NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());

        // Leap Feb 2024: day 31 clamps to Feb 29
        let feb_2024 = resolve_monthly_check_date(2024, 2, 31).unwrap();
        assert_eq!(feb_2024, NaiveDate::from_ymd_opt(2024, 2, 29).unwrap());

        // April: day 31 clamps to Apr 30
        let apr_2026 = resolve_monthly_check_date(2026, 4, 31).unwrap();
        assert_eq!(apr_2026, NaiveDate::from_ymd_opt(2026, 4, 30).unwrap());

        let target = SavingsTarget {
            id: "sav".to_string(),
            name: "Goal".to_string(),
            target_amount_minor: 10000,
            check_interval: "MONTHLY".to_string(),
            check_day: Some(31),
            custom_check_date: None,
            last_checked_date: None,
            is_active: true,
        };
        assert!(is_savings_check_due(&target, feb_2026).unwrap());
        assert!(is_savings_check_due(&target, feb_2024).unwrap());

        let checked_target = SavingsTarget {
            last_checked_date: Some("2026-02-28".to_string()),
            ..target
        };
        assert!(!is_savings_check_due(&checked_target, feb_2026).unwrap());
    }

    #[test]
    fn test_yearly_calendar_sql_aggregation() {
        let conn = init_in_memory_db().unwrap();

        conn.execute_batch(
            "
            INSERT INTO transactions VALUES ('t1', 10000, 'ADDITION', 'pm_cash', 'Salary', '2026-03-15', '2026-03-15T10:00:00Z', NULL);
            INSERT INTO transactions VALUES ('t2', 2500, 'SUBTRACTION', 'pm_upi', 'Lunch', '2026-03-15', '2026-03-15T13:00:00Z', NULL);
            INSERT INTO transactions VALUES ('t3', 1500, 'SUBTRACTION', 'pm_upi', 'Coffee', '2026-03-15', '2026-03-15T16:00:00Z', NULL);
            INSERT INTO transactions VALUES ('t4', 5000, 'SUBTRACTION', 'pm_cash', 'PrevYear', '2025-12-31', '2025-12-31T23:00:00Z', NULL);
            ",
        )
        .unwrap();

        let summary = get_year_calendar_db(&conn, 2026).unwrap();
        assert_eq!(summary.len(), 1);
        assert_eq!(summary[0].entry_date, "2026-03-15");
        assert_eq!(summary[0].total_add_minor, 10000);
        assert_eq!(summary[0].total_sub_minor, 4000);
        assert_eq!(summary[0].tx_count, 3);

        // Leap day aggregation
        add_transaction_db(
            &conn,
            CreateTransactionInput {
                amount_minor: 777,
                tx_type: "SUBTRACTION".to_string(),
                payment_method_id: "pm_cash".to_string(),
                note: "Leap day".to_string(),
                entry_date: "2024-02-29".to_string(),
            },
        )
        .unwrap();
        let leap_summary = get_year_calendar_db(&conn, 2024).unwrap();
        assert_eq!(leap_summary.len(), 1);
        assert_eq!(leap_summary[0].entry_date, "2024-02-29");
        assert_eq!(leap_summary[0].total_sub_minor, 777);
    }

    #[test]
    fn test_atomic_export_import_roundtrip_and_corrupted_rollback() {
        let mut conn = init_in_memory_db().unwrap();

        let custom_pm = create_payment_method_db(&conn, "Amex").unwrap();
        add_transaction_db(
            &conn,
            CreateTransactionInput {
                amount_minor: 4200,
                tx_type: "SUBTRACTION".to_string(),
                payment_method_id: custom_pm.id.clone(),
                note: "Book".to_string(),
                entry_date: "2026-04-01".to_string(),
            },
        )
        .unwrap();
        create_periodic_rule_db(
            &mut conn,
            CreatePeriodicRuleInput {
                amount_minor: 500,
                tx_type: "SUBTRACTION".to_string(),
                times_per_day: 1,
                start_date: "2026-04-01".to_string(),
                end_date: Some("2026-04-02".to_string()),
                payment_method_id: "pm_upi".to_string(),
                note: "Milk".to_string(),
            },
            "2026-04-02",
        )
        .unwrap();
        upsert_savings_target_db(
            &conn,
            UpsertSavingsTargetInput {
                id: Some("sav_1".to_string()),
                name: "Emergency".to_string(),
                target_amount_minor: 500000,
                check_interval: "MONTHLY".to_string(),
                check_day: Some(31),
                custom_check_date: None,
                is_active: true,
            },
        )
        .unwrap();

        let exported = export_backup_json_db(&conn).unwrap();

        // Wipe database
        conn.execute_batch(
            "DELETE FROM transactions; DELETE FROM periodic_rules; DELETE FROM savings_targets; DELETE FROM payment_methods; DELETE FROM app_settings;",
        )
        .unwrap();
        assert_eq!(
            conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM transactions", [], |r| r.get(0))
                .unwrap(),
            0
        );

        // Atomic import back
        import_backup_json_db(&mut conn, &exported).unwrap();

        // 1 manual + 2 periodic = 3 transactions
        assert_eq!(
            conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM transactions", [], |r| r.get(0))
                .unwrap(),
            3
        );
        assert_eq!(
            conn.query_row::<String, _, _>(
                "SELECT name FROM savings_targets WHERE id = 'sav_1'",
                [],
                |r| r.get(0)
            )
            .unwrap(),
            "Emergency"
        );

        // Corrupted JSON or broken foreign key must roll back completely without wiping existing DB!
        assert!(import_backup_json_db(&mut conn, "{ bad json").is_err());
        assert!(import_backup_json_db(
            &mut conn,
            r#"{"schema_version":1,"exported_at":"2026-01-01","settings":[],"payment_methods":[{"id":"pm1","name":"Cash","is_archived":false,"sort_order":1}],"periodic_rules":[],"transactions":[{"id":"t1","amount_minor":100,"tx_type":"SUBTRACTION","payment_method_id":"MISSING_PM","note":"","entry_date":"2026-01-01","created_at":"2026-01-01","rule_id":null}],"savings_targets":[]}"#
        ).is_err());

        // Existing 3 transactions must still be untouched!
        assert_eq!(
            conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM transactions", [], |r| r.get(0))
                .unwrap(),
            3
        );
    }
}
