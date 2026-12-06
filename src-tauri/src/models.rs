use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSetting {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentMethod {
    pub id: String,
    pub name: String,
    pub is_archived: bool,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeriodicRule {
    pub id: String,
    pub amount_minor: i64,
    pub tx_type: String,
    pub times_per_day: i64,
    pub start_date: String,
    pub end_date: Option<String>,
    pub payment_method_id: String,
    pub note: String,
    pub is_active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: String,
    pub amount_minor: i64,
    pub tx_type: String,
    pub payment_method_id: String,
    pub note: String,
    pub entry_date: String,
    pub created_at: String,
    pub rule_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavingsTarget {
    pub id: String,
    pub name: String,
    pub target_amount_minor: i64,
    pub check_interval: String,
    pub check_day: Option<i64>,
    pub custom_check_date: Option<String>,
    pub last_checked_date: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YearDaySummary {
    pub entry_date: String,
    pub total_add_minor: i64,
    pub total_sub_minor: i64,
    pub tx_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TotalsSummary {
    pub total_add_minor: i64,
    pub total_sub_minor: i64,
    pub net_balance_minor: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupPayload {
    pub schema_version: u32,
    pub exported_at: String,
    pub settings: Vec<AppSetting>,
    pub payment_methods: Vec<PaymentMethod>,
    pub periodic_rules: Vec<PeriodicRule>,
    pub transactions: Vec<Transaction>,
    pub savings_targets: Vec<SavingsTarget>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeletePaymentMethodResult {
    pub id: String,
    pub name: String,
    pub action: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateTransactionInput {
    pub amount_minor: i64,
    pub tx_type: String,
    pub payment_method_id: String,
    pub note: String,
    pub entry_date: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreatePeriodicRuleInput {
    pub amount_minor: i64,
    pub tx_type: String,
    pub times_per_day: i64,
    pub start_date: String,
    pub end_date: Option<String>,
    pub payment_method_id: String,
    pub note: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdatePeriodicRuleInput {
    pub id: String,
    pub amount_minor: i64,
    pub tx_type: String,
    pub times_per_day: i64,
    pub start_date: String,
    pub end_date: Option<String>,
    pub payment_method_id: String,
    pub note: String,
    pub is_active: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertSavingsTargetInput {
    pub id: Option<String>,
    pub name: String,
    pub target_amount_minor: i64,
    pub check_interval: String,
    pub check_day: Option<i64>,
    pub custom_check_date: Option<String>,
    pub is_active: bool,
}
