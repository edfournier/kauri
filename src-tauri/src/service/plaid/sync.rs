use crate::clients::plaid::{PlaidApi, PlaidCredentials, PlaidResult, PlaidTransaction, RemovedTransaction};
use crate::models::TransactionStatus;
use crate::secrets::Secret;
use crate::service::sync::{BankChanges, BankTransaction, RemovedBankTransaction};

pub(super) const SYNC_ATTEMPTS: usize = 3;

fn bank_transaction(transaction: PlaidTransaction) -> BankTransaction {
    BankTransaction {
        external_id: transaction.transaction_id,
        bank_account_external_id: transaction.account_id,
        date: transaction.date,
        description: transaction.name,
        merchant: transaction.merchant_name,
        amount_cents: -transaction.amount_cents,
        status: if transaction.pending {
            TransactionStatus::Pending
        } else {
            TransactionStatus::Posted
        },
        pending_external_id: transaction.pending_transaction_id,
    }
}

fn removed_transaction(removed: RemovedTransaction) -> RemovedBankTransaction {
    RemovedBankTransaction {
        external_id: removed.transaction_id,
        bank_account_external_id: removed.account_id,
    }
}

pub(super) async fn fetch_changes(
    api: &dyn PlaidApi,
    credentials: &PlaidCredentials,
    access_token: &Secret,
    cursor: Option<&str>,
) -> PlaidResult<BankChanges> {
    let mut changes = BankChanges {
        cursor: cursor.unwrap_or_default().to_string(),
        ..BankChanges::default()
    };

    loop {
        let page_cursor = Some(changes.cursor.as_str()).filter(|cursor| !cursor.is_empty());
        let page = api.sync_transactions(credentials, access_token, page_cursor).await?;

        changes.added.extend(page.added.into_iter().map(bank_transaction));
        changes.modified.extend(page.modified.into_iter().map(bank_transaction));
        changes
            .removed
            .extend(page.removed.into_iter().map(removed_transaction));
        changes.cursor = page.next_cursor;

        if !page.has_more {
            return Ok(changes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plaid_transaction(pending: bool) -> PlaidTransaction {
        PlaidTransaction {
            transaction_id: "posted".into(),
            account_id: "checking".into(),
            amount_cents: 1_299,
            iso_currency_code: Some("USD".into()),
            unofficial_currency_code: None,
            date: "2026-12-05".into(),
            authorized_date: None,
            name: "Coffee".into(),
            merchant_name: Some("Cafe".into()),
            pending,
            pending_transaction_id: Some("pending".into()),
            payment_channel: None,
            personal_finance_category: None,
        }
    }

    #[test]
    fn money_out_at_plaid_becomes_a_negative_kauri_amount() {
        let posted = bank_transaction(plaid_transaction(false));
        let mut refund = plaid_transaction(true);
        refund.amount_cents = -500;
        let refund = bank_transaction(refund);

        assert_eq!(posted.amount_cents, -1_299);
        assert_eq!(posted.status, TransactionStatus::Posted);
        assert_eq!(posted.pending_external_id.as_deref(), Some("pending"));
        assert_eq!(posted.bank_account_external_id, "checking");
        assert_eq!(refund.amount_cents, 500);
        assert_eq!(refund.status, TransactionStatus::Pending);
    }
}
