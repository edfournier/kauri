use std::collections::{HashMap, HashSet};

use uuid::Uuid;

use super::optional_text;
use crate::error::AppResult;
use crate::models::{BankConnection, BankConnectionStatus, BankProvider, TransactionOwnership, TransactionSource};
use crate::providers::{BankChanges, BankTransaction, RemovedBankTransaction};
use crate::service::dates::{days_apart, days_before, validated_date};
use crate::store::{BankSyncTransaction, BankSyncUpdate, ImportedTransaction, MatchCandidate, StoredImport};

const DEFAULT_DESCRIPTION: &str = "Bank transaction";
const MATCH_DAYS: u64 = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct SyncCounts {
    pub added: u32,
    pub updated: u32,
    pub matched: u32,
    pub removed: u32,
}

pub(super) struct PlannedSync {
    pub update: BankSyncUpdate,
    pub counts: SyncCounts,
}

pub(super) struct SyncSnapshot {
    imported: Vec<StoredImport>,
    candidates: HashMap<String, Vec<MatchCandidate>>,
}

#[derive(Clone, Copy)]
struct Feed<'a> {
    bank_account_id: &'a str,
    account_id: &'a str,
    import_from: &'a str,
}

type RowKey = (String, String);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    New,
    Imported,
    Matched,
}

struct PlannedRow<'a> {
    id: String,
    origin: Origin,
    current: Option<&'a StoredImport>,
    key: Option<RowKey>,
    imported: Option<ImportedTransaction>,
}

enum Located {
    Row(usize),
    UserOwned,
    Missing,
}

struct SyncPlan<'a> {
    source: TransactionSource,
    feeds: HashMap<&'a str, Feed<'a>>,
    known: HashMap<(&'a str, &'a str), &'a StoredImport>,
    candidates: &'a HashMap<String, Vec<MatchCandidate>>,
    rows: Vec<PlannedRow<'a>>,
    by_key: HashMap<RowKey, usize>,
    planned: HashSet<String>,
}

fn feeds(connection: &BankConnection) -> HashMap<&str, Feed<'_>> {
    connection
        .accounts
        .iter()
        .filter_map(|bank_account| {
            let account_id = bank_account.account_id.as_deref()?;
            let import_from = bank_account.import_from.as_deref()?;

            let feed = Feed {
                bank_account_id: &bank_account.id,
                account_id,
                import_from,
            };
            Some((bank_account.external_id.as_str(), feed))
        })
        .collect()
}

fn source(provider: BankProvider) -> TransactionSource {
    match provider {
        BankProvider::Plaid { .. } => TransactionSource::Plaid,
    }
}

fn imported(feed: Feed, id: &str, source: TransactionSource, transaction: BankTransaction) -> ImportedTransaction {
    let merchant = optional_text(transaction.merchant.as_deref());
    let description = optional_text(Some(&transaction.description))
        .or_else(|| merchant.clone())
        .unwrap_or_else(|| DEFAULT_DESCRIPTION.to_string());

    ImportedTransaction {
        id: id.to_string(),
        account_id: feed.account_id.to_string(),
        bank_account_id: feed.bank_account_id.to_string(),
        external_id: transaction.external_id,
        date: transaction.date,
        description,
        merchant,
        amount_cents: transaction.amount_cents,
        status: transaction.status,
        source,
    }
}

impl<'a> SyncPlan<'a> {
    fn plan_row(&mut self, id: String, origin: Origin, current: Option<&'a StoredImport>) -> usize {
        self.planned.insert(id.clone());
        self.rows.push(PlannedRow {
            id,
            origin,
            current,
            key: None,
            imported: None,
        });
        self.rows.len() - 1
    }

    fn set_key(&mut self, row: usize, key: RowKey) {
        if let Some(old_key) = self.rows[row].key.replace(key.clone()) {
            self.by_key.remove(&old_key);
        }
        self.by_key.insert(key, row);
    }

    fn locate(&mut self, feed: Feed<'_>, external_id: &str) -> Located {
        let key = (feed.bank_account_id.to_string(), external_id.to_string());
        if let Some(&row) = self.by_key.get(&key) {
            return Located::Row(row);
        }

        let Some(&current) = self.known.get(&(feed.bank_account_id, external_id)) else {
            return Located::Missing;
        };
        if !current.ownership.is_bank_owned() {
            return Located::UserOwned;
        }
        if self.planned.contains(&current.transaction.id) {
            return Located::Missing;
        }

        let row = self.plan_existing(current);
        self.set_key(row, key);
        Located::Row(row)
    }

    fn plan_existing(&mut self, current: &'a StoredImport) -> usize {
        let origin = if current.ownership == TransactionOwnership::Matched {
            Origin::Matched
        } else {
            Origin::Imported
        };
        self.plan_row(current.transaction.id.clone(), origin, Some(current))
    }

    fn locate_with_pending(&mut self, feed: Feed<'_>, transaction: &BankTransaction) -> Located {
        let located = self.locate(feed, &transaction.external_id);
        let Located::Missing = located else {
            return located;
        };

        match &transaction.pending_external_id {
            Some(pending_id) => match self.locate(feed, pending_id) {
                Located::UserOwned => Located::Missing,
                located => located,
            },
            None => Located::Missing,
        }
    }

    fn find_match(&self, feed: Feed<'_>, transaction: &BankTransaction) -> AppResult<Option<String>> {
        let Some(candidates) = self.candidates.get(feed.bank_account_id) else {
            return Ok(None);
        };

        let mut best: Option<(u64, &str)> = None;
        for candidate in candidates {
            if candidate.amount_cents != transaction.amount_cents || self.planned.contains(&candidate.id) {
                continue;
            }

            let distance = days_apart(&candidate.date, &transaction.date)?;
            let closer = best.is_none_or(|best| (distance, candidate.id.as_str()) < best);
            if distance <= MATCH_DAYS && closer {
                best = Some((distance, &candidate.id));
            }
        }
        Ok(best.map(|(_, id)| id.to_string()))
    }

    fn import(&mut self, transaction: BankTransaction) -> AppResult<()> {
        let Some(feed) = self.feeds.get(transaction.bank_account_external_id.as_str()).copied() else {
            return Ok(());
        };
        if validated_date(&transaction.date).is_err() {
            eprintln!(
                "skipping bank transaction {} with an invalid date {:?}",
                transaction.external_id, transaction.date
            );
            return Ok(());
        }

        let row = match self.locate_with_pending(feed, &transaction) {
            Located::UserOwned => return Ok(()),
            Located::Row(row) if transaction.amount_cents == 0 => {
                self.rows[row].imported = None;
                return Ok(());
            }
            Located::Row(row) => row,
            Located::Missing if transaction.amount_cents == 0 => return Ok(()),
            Located::Missing if transaction.date.as_str() < feed.import_from => return Ok(()),
            Located::Missing => match self.find_match(feed, &transaction)? {
                Some(id) => self.plan_row(id, Origin::Matched, None),
                None => self.plan_row(Uuid::new_v4().to_string(), Origin::New, None),
            },
        };

        self.set_key(row, (feed.bank_account_id.to_string(), transaction.external_id.clone()));
        let imported = imported(feed, &self.rows[row].id, self.source, transaction);
        self.rows[row].imported = Some(imported);
        Ok(())
    }

    fn remove(&mut self, removed: RemovedBankTransaction) {
        let Some(feed) = self.feeds.get(removed.bank_account_external_id.as_str()).copied() else {
            return;
        };

        if let Located::Row(row) = self.locate(feed, &removed.external_id) {
            self.rows[row].imported = None;
        }
    }

    fn remove_unreported(&mut self, imported: &'a [StoredImport], oldest: &HashMap<&str, String>) {
        let feeds: Vec<Feed<'a>> = self.feeds.values().copied().collect();
        for feed in feeds {
            let Some(oldest) = oldest.get(feed.bank_account_id) else {
                continue;
            };

            for current in imported {
                let in_feed =
                    current.ownership.is_bank_owned() && current.transaction.bank_account_id == feed.bank_account_id;
                if in_feed && current.transaction.date >= *oldest && !self.planned.contains(&current.transaction.id) {
                    self.plan_existing(current);
                }
            }
        }
    }

    fn rematch_freed_rows(&mut self) -> AppResult<()> {
        let mut reclaimed = HashSet::new();
        for row in 0..self.rows.len() {
            if self.rows[row].origin != Origin::New {
                continue;
            }
            let Some(new) = &self.rows[row].imported else {
                continue;
            };

            let mut best: Option<(u64, &str, usize)> = None;
            for (freed, planned) in self.rows.iter().enumerate() {
                let Some(StoredImport {
                    transaction: current, ..
                }) = planned.current
                else {
                    continue;
                };
                let usable = planned.imported.is_none()
                    && !reclaimed.contains(&freed)
                    && current.account_id == new.account_id
                    && current.amount_cents == new.amount_cents;
                if !usable {
                    continue;
                }

                let distance = days_apart(&current.date, &new.date)?;
                let closer = best.is_none_or(|(best_distance, best_id, _)| {
                    (distance, current.id.as_str()) < (best_distance, best_id)
                });
                if distance <= MATCH_DAYS && closer {
                    best = Some((distance, &current.id, freed));
                }
            }

            if let Some((_, _, freed)) = best {
                reclaimed.insert(freed);
                let mut imported = self.rows[row].imported.take().expect("checked above");
                imported.id = self.rows[freed].id.clone();
                self.rows[freed].imported = Some(imported);
            }
        }
        Ok(())
    }
}

fn oldest_reported_dates<'a>(
    feeds: &HashMap<&str, Feed<'a>>,
    transactions: &[BankTransaction],
) -> HashMap<&'a str, String> {
    let mut oldest: HashMap<&str, String> = HashMap::new();
    for transaction in transactions {
        let Some(feed) = feeds.get(transaction.bank_account_external_id.as_str()) else {
            continue;
        };
        if validated_date(&transaction.date).is_err() {
            continue;
        }

        let date = oldest
            .entry(feed.bank_account_id)
            .or_insert_with(|| transaction.date.clone());
        if transaction.date < *date {
            *date = transaction.date.clone();
        }
    }
    oldest
}

pub(super) async fn load_snapshot(
    connection: &BankConnection,
    sync: &mut dyn BankSyncTransaction,
) -> AppResult<SyncSnapshot> {
    let imported = sync.list_imported_transactions(&connection.id).await?;

    let mut candidates = HashMap::new();
    for feed in feeds(connection).values() {
        let from = days_before(feed.import_from, MATCH_DAYS)?;
        let found = sync.list_match_candidates(feed.account_id, &from).await?;
        candidates.insert(feed.bank_account_id.to_string(), found);
    }

    Ok(SyncSnapshot { imported, candidates })
}

pub(super) fn plan_sync(
    connection: &BankConnection,
    snapshot: &SyncSnapshot,
    changes: BankChanges,
    expected_cursor: Option<String>,
    synced_at: String,
) -> AppResult<PlannedSync> {
    let mut plan = SyncPlan {
        source: source(connection.provider),
        feeds: feeds(connection),
        known: snapshot
            .imported
            .iter()
            .map(|stored| {
                let row = &stored.transaction;
                ((row.bank_account_id.as_str(), row.external_id.as_str()), stored)
            })
            .collect(),
        candidates: &snapshot.candidates,
        rows: Vec::new(),
        by_key: HashMap::new(),
        planned: HashSet::new(),
    };

    let starts_over = expected_cursor.is_none();
    let reported: Vec<BankTransaction> = changes.added.into_iter().chain(changes.modified).collect();
    let oldest = oldest_reported_dates(&plan.feeds, &reported);

    for transaction in reported {
        plan.import(transaction)?;
    }
    for removed in changes.removed {
        plan.remove(removed);
    }
    if starts_over {
        plan.remove_unreported(&snapshot.imported, &oldest);
    }
    plan.rematch_freed_rows()?;

    let mut update = BankSyncUpdate {
        connection_id: connection.id.clone(),
        expected_cursor,
        cursor: changes.cursor,
        synced_at,
        status: BankConnectionStatus::Connected,
        inserts: Vec::new(),
        updates: Vec::new(),
        links: Vec::new(),
        unlinks: Vec::new(),
        deletes: Vec::new(),
    };
    let mut counts = SyncCounts::default();

    for row in plan.rows {
        match (row.origin, row.imported, row.current) {
            (Origin::New, Some(imported), _) => {
                counts.added += 1;
                update.inserts.push(imported);
            }
            (Origin::New, None, _) => {}
            (Origin::Imported, Some(imported), current)
                if current.is_some_and(|current| current.transaction == imported) => {}
            (Origin::Imported, Some(imported), _) => {
                counts.updated += 1;
                update.updates.push(imported);
            }
            (Origin::Imported, None, _) => {
                counts.removed += 1;
                update.deletes.push(row.id);
            }
            (Origin::Matched, Some(imported), None) => {
                counts.matched += 1;
                update.links.push(imported);
            }
            (Origin::Matched, Some(imported), Some(current))
                if current.transaction.external_id == imported.external_id => {}
            (Origin::Matched, Some(imported), Some(_)) => {
                counts.updated += 1;
                update.links.push(imported);
            }
            (Origin::Matched, None, None) => {}
            (Origin::Matched, None, Some(_)) => {
                counts.updated += 1;
                update.unlinks.push(row.id);
            }
        }
    }
    Ok(PlannedSync { update, counts })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        Account, AccountType, BankAccount, BankAccountKind, BankConnectionStatus, BankProvider, BudgetCategory,
        CategoryKind, FinanceTransaction, PlaidEnvironment, TransactionOwnership, TransactionSource, TransactionStatus,
    };
    use crate::store::{
        AccountStore, BankAccountLinks, BankConnectionStore, BankLinkUpdate, CategoryStore, SqliteStore,
        TransactionStore,
    };

    const IMPORT_FROM: &str = "2026-11-01";

    fn bank_account(id: &str, account_id: Option<&str>) -> BankAccount {
        BankAccount {
            id: id.into(),
            connection_id: "bank".into(),
            account_id: account_id.map(String::from),
            external_id: format!("plaid-{id}"),
            name: format!("Account {id}"),
            official_name: None,
            mask: None,
            kind: BankAccountKind::Checking,
            iso_currency_code: None,
            import_from: account_id.map(|_| IMPORT_FROM.to_string()),
        }
    }

    fn connection() -> BankConnection {
        BankConnection {
            id: "bank".into(),
            provider: BankProvider::Plaid {
                environment: PlaidEnvironment::Sandbox,
            },
            external_id: "item".into(),
            institution_id: None,
            institution_name: None,
            status: BankConnectionStatus::Connected,
            created_at: "2026-12-01T00:00:00Z".into(),
            last_synced_at: None,
            accounts: vec![bank_account("checking", Some("mine")), bank_account("savings", None)],
        }
    }

    async fn store() -> SqliteStore {
        let store = SqliteStore::open_in_memory().await.unwrap();
        let mut connection = connection();
        for bank_account in &mut connection.accounts {
            bank_account.account_id = None;
            bank_account.import_from = None;
        }
        store.insert_bank_connection(&connection).await.unwrap();
        store
            .update_bank_links(&BankLinkUpdate {
                new_accounts: vec![Account {
                    id: "mine".into(),
                    name: "Checking".into(),
                    account_type: AccountType::Checking,
                    link: None,
                }],
                renamed_accounts: Vec::new(),
                links: vec![BankAccountLinks {
                    bank_account_id: "checking".into(),
                    expected_account_id: None,
                    account_id: Some("mine".into()),
                    import_from: Some(IMPORT_FROM.into()),
                }],
                clear_sync_cursor: None,
            })
            .await
            .unwrap();
        store
    }

    fn bank_transaction(external_id: &str, date: &str, amount_cents: i64) -> BankTransaction {
        BankTransaction {
            external_id: external_id.into(),
            bank_account_external_id: "plaid-checking".into(),
            date: date.into(),
            description: " Coffee ".into(),
            merchant: Some("Cafe".into()),
            amount_cents,
            status: TransactionStatus::Posted,
            pending_external_id: None,
        }
    }

    fn removed(external_id: &str) -> RemovedBankTransaction {
        RemovedBankTransaction {
            external_id: external_id.into(),
            bank_account_external_id: "plaid-checking".into(),
        }
    }

    async fn plan_for(
        store: &SqliteStore,
        connection: &BankConnection,
        changes: BankChanges,
        expected_cursor: Option<String>,
    ) -> BankSyncUpdate {
        let mut sync = store.begin_bank_sync().await.unwrap();
        let snapshot = load_snapshot(connection, sync.as_mut()).await.unwrap();
        drop(sync);
        plan_sync(
            connection,
            &snapshot,
            changes,
            expected_cursor,
            "2026-12-13T00:00:00Z".into(),
        )
        .unwrap()
        .update
    }

    async fn plan(store: &SqliteStore, changes: BankChanges) -> BankSyncUpdate {
        let expected_cursor = store.find_sync_cursor("bank").await.unwrap();
        plan_for(store, &connection(), changes, expected_cursor).await
    }

    async fn apply_to(store: &SqliteStore, connection: &BankConnection, mut changes: BankChanges) -> BankSyncUpdate {
        let expected_cursor = store.find_sync_cursor("bank").await.unwrap();
        changes.cursor = format!("{}+", expected_cursor.clone().unwrap_or_default());

        let update = plan_for(store, connection, changes, expected_cursor).await;
        store.apply_bank_sync(&update).await.unwrap();
        update
    }

    async fn apply(store: &SqliteStore, changes: BankChanges) -> BankSyncUpdate {
        apply_to(store, &connection(), changes).await
    }

    async fn transactions(store: &SqliteStore) -> Vec<FinanceTransaction> {
        store.all_transactions().await.unwrap()
    }

    async fn categorize_as_coffee(store: &SqliteStore, transaction_id: &str) {
        store
            .insert_category(&BudgetCategory {
                id: "coffee".into(),
                name: "Coffee".into(),
                kind: CategoryKind::Expense,
            })
            .await
            .unwrap();
        store
            .set_transaction_classification(transaction_id, Some("coffee"), false)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn imports_new_transactions_into_the_linked_account_uncategorized() {
        let store = store().await;

        let update = plan(
            &store,
            BankChanges {
                added: vec![bank_transaction("t1", "2026-12-05", -450)],
                ..BankChanges::default()
            },
        )
        .await;

        assert_eq!(update.inserts.len(), 1);
        let inserted = &update.inserts[0];
        assert_eq!(inserted.account_id, "mine");
        assert_eq!(inserted.bank_account_id, "checking");
        assert_eq!(inserted.external_id, "t1");
        assert_eq!(inserted.description, "Coffee");
        assert_eq!(inserted.merchant.as_deref(), Some("Cafe"));
        assert_eq!(inserted.amount_cents, -450);
    }

    #[tokio::test]
    async fn skips_unlinked_accounts_zero_amounts_bad_dates_and_anything_before_the_window() {
        let store = store().await;
        let mut savings = bank_transaction("savings-1", "2026-12-05", -450);
        savings.bank_account_external_id = "plaid-savings".into();
        let mut unknown = bank_transaction("unknown-1", "2026-12-05", -450);
        unknown.bank_account_external_id = "plaid-new".into();

        let update = plan(
            &store,
            BankChanges {
                added: vec![
                    savings,
                    unknown,
                    bank_transaction("zero", "2026-12-05", 0),
                    bank_transaction("bad-date", "2026-12-32", -100),
                    bank_transaction("old", "2026-10-31", -100),
                    bank_transaction("first-day", IMPORT_FROM, -100),
                ],
                ..BankChanges::default()
            },
        )
        .await;

        let imported: Vec<_> = update.inserts.iter().map(|t| t.external_id.as_str()).collect();
        assert_eq!(imported, ["first-day"]);
    }

    #[tokio::test]
    async fn a_posted_transaction_replaces_its_pending_one_and_keeps_the_category() {
        let store = store().await;
        let mut pending = bank_transaction("pending-1", "2026-12-05", -450);
        pending.status = TransactionStatus::Pending;
        apply(
            &store,
            BankChanges {
                added: vec![pending],
                ..BankChanges::default()
            },
        )
        .await;
        let id = transactions(&store).await[0].id.clone();
        categorize_as_coffee(&store, &id).await;

        let mut posted = bank_transaction("posted-1", "2026-12-07", -500);
        posted.pending_external_id = Some("pending-1".into());
        let update = apply(
            &store,
            BankChanges {
                added: vec![posted],
                removed: vec![removed("pending-1")],
                ..BankChanges::default()
            },
        )
        .await;

        assert_eq!(
            (update.inserts.len(), update.updates.len(), update.deletes.len()),
            (0, 1, 0)
        );
        let all = transactions(&store).await;
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].id, id);
        assert_eq!(all[0].status, TransactionStatus::Posted);
        assert_eq!(all[0].date, "2026-12-07");
        assert_eq!(all[0].amount_cents, -500);
        assert_eq!(all[0].category_id.as_deref(), Some("coffee"));
    }

    async fn card_side(store: &SqliteStore) -> String {
        store
            .insert_account(&Account {
                id: "visa".into(),
                name: "Visa".into(),
                account_type: AccountType::CreditCard,
                link: None,
            })
            .await
            .unwrap();
        store
            .insert_transaction(&FinanceTransaction {
                id: "card-side".into(),
                date: "2026-12-06".into(),
                description: "Payment received".into(),
                merchant: None,
                amount_cents: 450,
                status: TransactionStatus::Posted,
                category_id: None,
                category_hint: None,
                account_id: "visa".into(),
                source: TransactionSource::Manual,
                transfer: true,
                transfer_counterpart: None,
                ownership: TransactionOwnership::Manual,
            })
            .await
            .unwrap();
        "card-side".into()
    }

    async fn counterpart_of(store: &SqliteStore, id: &str) -> Option<String> {
        let transaction = store.find_transaction(id).await.unwrap().unwrap();
        assert!(transaction.transfer);
        transaction
            .transfer_counterpart
            .map(|counterpart| counterpart.transaction_id)
    }

    #[tokio::test]
    async fn a_linked_transfer_stays_linked_through_updates_and_is_one_sided_once_the_bank_removes_it() {
        let store = store().await;
        let card_side = card_side(&store).await;
        let mut pending = bank_transaction("pending-1", "2026-12-05", -450);
        pending.status = TransactionStatus::Pending;
        apply(
            &store,
            BankChanges {
                added: vec![pending],
                ..BankChanges::default()
            },
        )
        .await;
        let id = transactions(&store)
            .await
            .into_iter()
            .find(|t| t.account_id == "mine")
            .unwrap()
            .id;
        assert!(store.link_transfer(&id, &card_side).await.unwrap());

        let mut posted = bank_transaction("posted-1", "2026-12-06", -450);
        posted.pending_external_id = Some("pending-1".into());
        apply(
            &store,
            BankChanges {
                added: vec![posted],
                removed: vec![removed("pending-1")],
                ..BankChanges::default()
            },
        )
        .await;
        apply(
            &store,
            BankChanges {
                modified: vec![bank_transaction("posted-1", "2026-12-07", -450)],
                ..BankChanges::default()
            },
        )
        .await;

        assert_eq!(counterpart_of(&store, &id).await.as_deref(), Some(card_side.as_str()));
        assert_eq!(counterpart_of(&store, &card_side).await, Some(id.clone()));

        apply(
            &store,
            BankChanges {
                removed: vec![removed("posted-1")],
                ..BankChanges::default()
            },
        )
        .await;

        assert!(store.find_transaction(&id).await.unwrap().is_none());
        assert_eq!(counterpart_of(&store, &card_side).await, None);
    }

    #[tokio::test]
    async fn a_matched_transfer_keeps_its_link() {
        let store = store().await;
        let card_side = card_side(&store).await;
        hand_entered(&store, "payment", "2026-12-05", -450).await;
        assert!(store.link_transfer("payment", &card_side).await.unwrap());

        let update = apply(
            &store,
            BankChanges {
                added: vec![bank_transaction("t1", "2026-12-05", -450)],
                ..BankChanges::default()
            },
        )
        .await;

        assert_eq!(adopted_ids(&update), [("t1", "payment")]);
        assert_eq!(
            counterpart_of(&store, "payment").await.as_deref(),
            Some(card_side.as_str())
        );
    }

    #[tokio::test]
    async fn pending_and_posted_in_the_same_sync_become_one_transaction() {
        let store = store().await;
        let mut pending = bank_transaction("pending-1", "2026-12-05", -450);
        pending.status = TransactionStatus::Pending;
        let mut posted = bank_transaction("posted-1", "2026-12-06", -450);
        posted.pending_external_id = Some("pending-1".into());

        apply(
            &store,
            BankChanges {
                added: vec![pending, posted],
                removed: vec![removed("pending-1")],
                ..BankChanges::default()
            },
        )
        .await;

        let all = transactions(&store).await;
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].status, TransactionStatus::Posted);
    }

    #[tokio::test]
    async fn modified_transactions_update_in_place_and_removed_ones_are_deleted() {
        let store = store().await;
        apply(
            &store,
            BankChanges {
                added: vec![
                    bank_transaction("t1", "2026-12-05", -450),
                    bank_transaction("t2", "2026-12-06", 2_000),
                ],
                ..BankChanges::default()
            },
        )
        .await;

        let mut changed = bank_transaction("t1", "2026-12-05", -475);
        changed.description = "Coffee and tip".into();
        let update = apply(
            &store,
            BankChanges {
                modified: vec![changed],
                removed: vec![removed("t2"), removed("never-seen")],
                ..BankChanges::default()
            },
        )
        .await;

        assert_eq!(
            (update.inserts.len(), update.updates.len(), update.deletes.len()),
            (0, 1, 1)
        );
        let all = transactions(&store).await;
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].description, "Coffee and tip");
        assert_eq!(all[0].amount_cents, -475);
        assert_eq!(all[0].source, TransactionSource::Plaid);
    }

    #[tokio::test]
    async fn a_modified_transaction_not_imported_yet_is_added() {
        let store = store().await;

        let update = plan(
            &store,
            BankChanges {
                modified: vec![bank_transaction("t1", "2026-12-05", -450)],
                ..BankChanges::default()
            },
        )
        .await;

        assert_eq!(update.inserts.len(), 1);
    }

    #[tokio::test]
    async fn an_imported_transaction_is_never_imported_twice() {
        let store = store().await;
        let changes = BankChanges {
            added: vec![bank_transaction("t1", "2026-12-05", -450)],
            ..BankChanges::default()
        };

        apply(&store, changes.clone()).await;
        let again = apply(&store, changes).await;

        assert_eq!((again.inserts.len(), again.updates.len()), (0, 0));
        assert_eq!(transactions(&store).await.len(), 1);
    }

    #[tokio::test]
    async fn removals_never_touch_transactions_the_bank_did_not_import() {
        let store = store().await;
        hand_entered(&store, "manual", "2026-12-05", -450).await;

        let update = plan(
            &store,
            BankChanges {
                removed: vec![removed("manual")],
                ..BankChanges::default()
            },
        )
        .await;

        assert!(update.deletes.is_empty());
    }

    #[tokio::test]
    async fn a_voided_transaction_is_deleted() {
        let store = store().await;
        apply(
            &store,
            BankChanges {
                added: vec![bank_transaction("t1", "2026-12-05", -450)],
                ..BankChanges::default()
            },
        )
        .await;

        let update = apply(
            &store,
            BankChanges {
                modified: vec![bank_transaction("t1", "2026-12-05", 0)],
                ..BankChanges::default()
            },
        )
        .await;

        assert_eq!(update.deletes.len(), 1);
        assert!(transactions(&store).await.is_empty());
    }

    #[tokio::test]
    async fn after_a_relink_the_old_account_keeps_its_history_and_syncing_goes_on() {
        let store = store().await;
        apply(
            &store,
            BankChanges {
                added: vec![bank_transaction("t1", "2026-12-05", -450)],
                ..BankChanges::default()
            },
        )
        .await;
        store
            .insert_account(&Account {
                id: "other".into(),
                name: "Other".into(),
                account_type: AccountType::Checking,
                link: None,
            })
            .await
            .unwrap();
        let mut relinked = connection();
        relinked.accounts[0].account_id = Some("other".into());
        store
            .update_bank_links(&BankLinkUpdate {
                links: vec![BankAccountLinks {
                    bank_account_id: "checking".into(),
                    expected_account_id: Some("mine".into()),
                    account_id: Some("other".into()),
                    import_from: Some(IMPORT_FROM.into()),
                }],
                ..BankLinkUpdate::default()
            })
            .await
            .unwrap();

        let mut changed = bank_transaction("t1", "2026-12-05", -475);
        changed.description = "Changed".into();
        let update = apply_to(
            &store,
            &relinked,
            BankChanges {
                added: vec![bank_transaction("t2", "2026-12-06", -100)],
                modified: vec![changed],
                removed: vec![removed("t1")],
                ..BankChanges::default()
            },
        )
        .await;

        assert!(update.updates.is_empty() && update.deletes.is_empty());
        let all = transactions(&store).await;
        let kept = all.iter().find(|transaction| transaction.account_id == "mine").unwrap();
        let new = all
            .iter()
            .find(|transaction| transaction.account_id == "other")
            .unwrap();
        assert_eq!((kept.description.as_str(), kept.amount_cents), ("Coffee", -450));
        assert_eq!(new.amount_cents, -100);
        assert_eq!(all.len(), 2);
    }

    async fn hand_entered(store: &SqliteStore, id: &str, date: &str, amount_cents: i64) {
        store
            .insert_transaction(&FinanceTransaction {
                id: id.into(),
                date: date.into(),
                description: "Latte".into(),
                merchant: None,
                amount_cents,
                status: TransactionStatus::Posted,
                category_id: None,
                category_hint: None,
                account_id: "mine".into(),
                source: TransactionSource::Manual,
                transfer: false,
                transfer_counterpart: None,
                ownership: TransactionOwnership::Manual,
            })
            .await
            .unwrap();
    }

    fn adopted_ids(update: &BankSyncUpdate) -> Vec<(&str, &str)> {
        update
            .links
            .iter()
            .map(|adopted| (adopted.external_id.as_str(), adopted.id.as_str()))
            .collect()
    }

    #[tokio::test]
    async fn a_bank_transaction_is_merged_into_the_one_entered_by_hand() {
        let store = store().await;
        hand_entered(&store, "latte", "2026-12-04", -450).await;
        categorize_as_coffee(&store, "latte").await;

        let update = apply(
            &store,
            BankChanges {
                added: vec![bank_transaction("t1", "2026-12-05", -450)],
                ..BankChanges::default()
            },
        )
        .await;

        assert_eq!(adopted_ids(&update), [("t1", "latte")]);
        assert!(update.inserts.is_empty());
        let all = transactions(&store).await;
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].description, "Latte");
        assert_eq!(all[0].date, "2026-12-04");
        assert_eq!(all[0].category_id.as_deref(), Some("coffee"));
        assert_eq!(all[0].source, TransactionSource::Manual);

        let mut changed = bank_transaction("t1", "2026-12-06", -475);
        changed.status = TransactionStatus::Pending;
        let later = apply(
            &store,
            BankChanges {
                modified: vec![changed],
                ..BankChanges::default()
            },
        )
        .await;
        let refreshed = transactions(&store).await;
        assert!(later.links.is_empty() && later.updates.is_empty());
        assert_eq!(
            (refreshed[0].description.as_str(), refreshed[0].date.as_str()),
            ("Latte", "2026-12-04")
        );
        assert_eq!(
            (refreshed[0].amount_cents, refreshed[0].status),
            (-450, TransactionStatus::Posted)
        );
        assert_eq!(refreshed[0].category_id.as_deref(), Some("coffee"));
    }

    #[tokio::test]
    async fn a_matched_transaction_keeps_its_details_when_the_bank_sends_it_again() {
        let store = store().await;
        hand_entered(&store, "latte", "2026-12-04", -450).await;
        let changes = BankChanges {
            added: vec![bank_transaction("t1", "2026-12-05", -450)],
            ..BankChanges::default()
        };
        apply(&store, changes.clone()).await;

        let again = apply(&store, changes).await;

        assert!(again.links.is_empty() && again.updates.is_empty() && again.inserts.is_empty());
        let all = transactions(&store).await;
        assert_eq!(
            (all[0].description.as_str(), all[0].date.as_str()),
            ("Latte", "2026-12-04")
        );
    }

    #[tokio::test]
    async fn a_matched_transaction_the_bank_drops_goes_back_to_being_typed_by_hand() {
        let store = store().await;
        hand_entered(&store, "latte", "2026-12-04", -450).await;
        hand_entered(&store, "bagel", "2026-12-04", -300).await;
        apply(
            &store,
            BankChanges {
                added: vec![
                    bank_transaction("t1", "2026-12-05", -450),
                    bank_transaction("t2", "2026-12-05", -300),
                ],
                ..BankChanges::default()
            },
        )
        .await;

        let update = apply(
            &store,
            BankChanges {
                modified: vec![bank_transaction("t2", "2026-12-05", 0)],
                removed: vec![removed("t1")],
                ..BankChanges::default()
            },
        )
        .await;

        assert_eq!(update.unlinks.len(), 2);
        assert!(update.deletes.is_empty());
        let all = transactions(&store).await;
        assert_eq!(all.len(), 2);
        assert!(all
            .iter()
            .all(|transaction| transaction.source == TransactionSource::Manual));
        assert!(store.list_imported_transactions("bank").await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_match_made_in_this_sync_keeps_its_details_and_is_never_deleted() {
        let store = store().await;
        hand_entered(&store, "latte", "2026-12-04", -450).await;
        hand_entered(&store, "bagel", "2026-12-04", -300).await;
        let mut pending = bank_transaction("pending-1", "2026-12-04", -450);
        pending.status = TransactionStatus::Pending;
        let mut posted = bank_transaction("posted-1", "2026-12-06", -450);
        posted.pending_external_id = Some("pending-1".into());

        let update = apply(
            &store,
            BankChanges {
                added: vec![pending, posted, bank_transaction("t2", "2026-12-05", -300)],
                removed: vec![removed("t2")],
                ..BankChanges::default()
            },
        )
        .await;

        assert_eq!(adopted_ids(&update), [("posted-1", "latte")]);
        assert!(update.deletes.is_empty() && update.updates.is_empty() && update.unlinks.is_empty());
        let all = transactions(&store).await;
        assert_eq!(all.len(), 2);
        let latte = all.iter().find(|transaction| transaction.id == "latte").unwrap();
        assert_eq!(
            (latte.date.as_str(), latte.status),
            ("2026-12-04", TransactionStatus::Posted)
        );
    }

    #[tokio::test]
    async fn the_closest_date_wins_then_the_lower_id_and_each_is_used_once() {
        let store = store().await;
        hand_entered(&store, "far", "2026-12-02", -450).await;
        hand_entered(&store, "b-next-day", "2026-12-06", -450).await;
        hand_entered(&store, "a-day-before", "2026-12-04", -450).await;

        let update = plan(
            &store,
            BankChanges {
                added: vec![
                    bank_transaction("t1", "2026-12-05", -450),
                    bank_transaction("t2", "2026-12-05", -450),
                    bank_transaction("t3", "2026-12-05", -450),
                    bank_transaction("t4", "2026-12-05", -450),
                ],
                ..BankChanges::default()
            },
        )
        .await;

        assert_eq!(
            adopted_ids(&update),
            [("t1", "a-day-before"), ("t2", "b-next-day"), ("t3", "far")]
        );
        assert_eq!(update.inserts.len(), 1);
    }

    #[tokio::test]
    async fn only_the_same_amount_within_three_days_matches() {
        let store = store().await;
        hand_entered(&store, "other-amount", "2026-12-05", -451).await;
        hand_entered(&store, "too-early", "2026-12-01", -450).await;
        hand_entered(&store, "too-late", "2026-12-09", -450).await;

        let update = plan(
            &store,
            BankChanges {
                added: vec![bank_transaction("t1", "2026-12-05", -450)],
                ..BankChanges::default()
            },
        )
        .await;

        assert!(update.links.is_empty());
        assert_eq!(update.inserts.len(), 1);
    }

    #[tokio::test]
    async fn transactions_this_bank_account_imported_are_never_matched() {
        let store = store().await;
        apply(
            &store,
            BankChanges {
                added: vec![bank_transaction("t1", "2026-12-05", -450)],
                ..BankChanges::default()
            },
        )
        .await;

        let update = plan(
            &store,
            BankChanges {
                added: vec![bank_transaction("t2", "2026-12-05", -450)],
                ..BankChanges::default()
            },
        )
        .await;

        assert!(update.links.is_empty());
        assert_eq!(update.inserts.len(), 1);
    }

    #[tokio::test]
    async fn a_matched_pending_transaction_becomes_posted_later() {
        let store = store().await;
        hand_entered(&store, "latte", "2026-12-04", -450).await;
        let mut pending = bank_transaction("pending-1", "2026-12-04", -450);
        pending.status = TransactionStatus::Pending;
        apply(
            &store,
            BankChanges {
                added: vec![pending],
                ..BankChanges::default()
            },
        )
        .await;

        let mut posted = bank_transaction("posted-1", "2026-12-06", -450);
        posted.pending_external_id = Some("pending-1".into());
        apply(
            &store,
            BankChanges {
                added: vec![posted],
                removed: vec![removed("pending-1")],
                ..BankChanges::default()
            },
        )
        .await;

        let all = transactions(&store).await;
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].id, "latte");
        assert_eq!(all[0].status, TransactionStatus::Posted);
        assert_eq!(all[0].date, "2026-12-04");
    }

    fn pending(external_id: &str, date: &str, amount_cents: i64) -> BankTransaction {
        let mut transaction = bank_transaction(external_id, date, amount_cents);
        transaction.status = TransactionStatus::Pending;
        transaction
    }

    #[tokio::test]
    async fn a_posted_transaction_without_its_pending_id_takes_the_place_of_the_removed_one() {
        let store = store().await;
        hand_entered(&store, "latte", "2026-12-04", -450).await;
        apply(
            &store,
            BankChanges {
                added: vec![pending("p1", "2026-12-04", -450), pending("p2", "2026-12-04", -300)],
                ..BankChanges::default()
            },
        )
        .await;
        let bagel = transactions(&store)
            .await
            .into_iter()
            .find(|transaction| transaction.amount_cents == -300)
            .unwrap();
        categorize_as_coffee(&store, &bagel.id).await;

        let update = apply(
            &store,
            BankChanges {
                added: vec![
                    bank_transaction("q1", "2026-12-05", -450),
                    bank_transaction("q2", "2026-12-05", -300),
                ],
                removed: vec![removed("p1"), removed("p2")],
                ..BankChanges::default()
            },
        )
        .await;

        assert!(update.inserts.is_empty() && update.deletes.is_empty() && update.unlinks.is_empty());
        assert_eq!(adopted_ids(&update), [("q1", "latte")]);
        let all = transactions(&store).await;
        assert_eq!(all.len(), 2);
        let bagel = all.iter().find(|transaction| transaction.id == bagel.id).unwrap();
        assert_eq!(bagel.status, TransactionStatus::Posted);
        assert_eq!(bagel.category_id.as_deref(), Some("coffee"));
    }

    #[tokio::test]
    async fn a_bank_row_from_an_earlier_link_that_is_matched_is_only_unlinked_when_removed() {
        let store = store().await;
        store
            .insert_transaction(&FinanceTransaction {
                id: "old-card".into(),
                date: "2026-12-04".into(),
                description: "Old card".into(),
                merchant: None,
                amount_cents: -450,
                status: TransactionStatus::Posted,
                category_id: None,
                category_hint: None,
                account_id: "mine".into(),
                source: TransactionSource::Plaid,
                transfer: false,
                transfer_counterpart: None,
                ownership: TransactionOwnership::Manual,
            })
            .await
            .unwrap();
        apply(
            &store,
            BankChanges {
                added: vec![bank_transaction("t1", "2026-12-05", -450)],
                ..BankChanges::default()
            },
        )
        .await;

        let mut changed = bank_transaction("t1", "2026-12-06", -450);
        changed.description = "Changed".into();
        let changed_update = apply(
            &store,
            BankChanges {
                modified: vec![changed],
                ..BankChanges::default()
            },
        )
        .await;
        let removed_update = apply(
            &store,
            BankChanges {
                removed: vec![removed("t1")],
                ..BankChanges::default()
            },
        )
        .await;

        assert!(changed_update.updates.is_empty());
        assert_eq!(removed_update.unlinks, ["old-card"]);
        assert!(removed_update.deletes.is_empty());
        let all = transactions(&store).await;
        assert_eq!(
            (all[0].id.as_str(), all[0].description.as_str(), all[0].date.as_str()),
            ("old-card", "Old card", "2026-12-04")
        );
    }

    #[tokio::test]
    async fn a_sync_that_starts_over_removes_what_the_bank_no_longer_reports() {
        let store = store().await;
        apply(
            &store,
            BankChanges {
                added: vec![
                    bank_transaction("old", "2026-11-20", -100),
                    bank_transaction("kept", "2026-12-01", -200),
                    pending("p1", "2026-12-04", -450),
                    bank_transaction("gone", "2026-12-03", -999),
                ],
                ..BankChanges::default()
            },
        )
        .await;
        let p1 = transactions(&store)
            .await
            .into_iter()
            .find(|transaction| transaction.amount_cents == -450)
            .unwrap();

        let update = plan_for(
            &store,
            &connection(),
            BankChanges {
                added: vec![
                    bank_transaction("kept", "2026-12-01", -200),
                    bank_transaction("q1", "2026-12-05", -450),
                ],
                ..BankChanges::default()
            },
            None,
        )
        .await;

        assert!(update.inserts.is_empty());
        assert_eq!(update.deletes.len(), 1);
        let updated: Vec<(&str, &str)> = update
            .updates
            .iter()
            .map(|imported| (imported.external_id.as_str(), imported.id.as_str()))
            .collect();
        assert_eq!(updated, [("q1", p1.id.as_str())]);
    }
}
