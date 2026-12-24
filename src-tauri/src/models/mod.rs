mod accounts;
mod banks;
mod budget;
mod plaid;
mod settings;
mod transactions;

pub use accounts::{Account, AccountDetails, AccountLink, AccountType};
pub use banks::{
    BankAccount, BankAccountChanges, BankAccountChoice, BankAccountKind, BankAccountTarget, BankConnection,
    BankConnectionStatus, BankDisconnection, BankLinkResult, BankLinkStart, BankProvider, BankProviderKind,
    BankSyncFailure, BankSyncResult, ExistingAccountForBank, NewAccountFromBank,
};
pub use budget::{BudgetCategory, BudgetCategoryUpdate, CategoryKind, MonthlyPlan, NewBudgetCategory};
pub use plaid::{PlaidEnvironment, PlaidLinkSuccess, PlaidLinkToken};
pub use settings::{Setting, SettingChange, SettingId, SettingState};
pub use transactions::{
    CategoryChoice, CategoryFilter, FinanceTransaction, TransactionClassification, TransactionDetails,
    TransactionDirection, TransactionOwnership, TransactionQuery, TransactionSource, TransactionStatus,
    TransferCounterpart,
};

pub const MAX_SAFE_CENTS: i64 = 9_007_199_254_740_991;

macro_rules! text_enum {
    ($type:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        impl $type {
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text,)+
                }
            }

            pub fn parse(value: &str) -> Option<Self> {
                match value {
                    $($text => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

pub(crate) use text_enum;
