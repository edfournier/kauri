mod accounts;
mod banks;
mod budget;
mod dates;
mod sync;
mod transactions;

pub use accounts::AccountService;
pub use banks::BankService;
pub use budget::BudgetService;
pub use transactions::TransactionService;

fn optional_text(value: Option<&str>) -> Option<String> {
    value.map(str::trim).filter(|value| !value.is_empty()).map(String::from)
}
