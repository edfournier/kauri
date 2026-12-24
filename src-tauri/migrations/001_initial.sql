CREATE TABLE categories (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL COLLATE NOCASE,
    kind TEXT NOT NULL CHECK (kind IN ('expense', 'income')),
    UNIQUE (kind, name)
);

CREATE TABLE category_plans (
    month TEXT NOT NULL,
    category_id TEXT NOT NULL REFERENCES categories (id) ON DELETE CASCADE,
    amount_cents INTEGER NOT NULL CHECK (amount_cents >= 0),
    PRIMARY KEY (month, category_id)
);

CREATE TABLE accounts (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL COLLATE NOCASE,
    account_type TEXT NOT NULL CHECK (account_type IN ('checking', 'savings', 'credit_card', 'cash', 'other'))
);

CREATE TABLE transactions (
    id TEXT PRIMARY KEY NOT NULL,
    date TEXT NOT NULL,
    description TEXT NOT NULL,
    merchant TEXT,
    amount_cents INTEGER NOT NULL CHECK (amount_cents <> 0),
    status TEXT NOT NULL CHECK (status IN ('posted', 'pending')),
    category_id TEXT REFERENCES categories (id) ON DELETE SET NULL,
    category_hint TEXT,
    account_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    source TEXT NOT NULL CHECK (source IN ('manual', 'plaid', 'demo')),
    bank_account_id TEXT REFERENCES bank_accounts (id) ON DELETE SET NULL,
    external_id TEXT,
    matched INTEGER NOT NULL DEFAULT 0 CHECK (matched IN (0, 1)),
    transfer INTEGER NOT NULL DEFAULT 0 CHECK (transfer IN (0, 1)),
    transfer_counterpart_id TEXT UNIQUE REFERENCES transactions (id) ON DELETE SET NULL,
    UNIQUE (bank_account_id, external_id),
    CHECK ((bank_account_id IS NULL) OR (external_id IS NOT NULL)),
    CHECK ((transfer = 0) OR (category_id IS NULL)),
    CHECK ((transfer_counterpart_id IS NULL) OR (transfer = 1)),
    CHECK ((transfer_counterpart_id IS NULL) OR (transfer_counterpart_id <> id))
);

CREATE INDEX transactions_date_idx ON transactions (date);
CREATE INDEX transactions_category_idx ON transactions (category_id);
CREATE INDEX transactions_account_idx ON transactions (account_id, date);

CREATE TABLE settings (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);

CREATE TABLE bank_connections (
    id TEXT PRIMARY KEY NOT NULL,
    provider TEXT NOT NULL CHECK (provider IN ('plaid')),
    external_id TEXT NOT NULL,
    plaid_environment TEXT CHECK (plaid_environment IN ('sandbox', 'production')),
    institution_id TEXT,
    institution_name TEXT,
    status TEXT NOT NULL CHECK (status IN ('connected', 'reconnect_required')),
    sync_cursor TEXT,
    created_at TEXT NOT NULL,
    last_synced_at TEXT,
    UNIQUE (provider, external_id),
    CHECK ((provider = 'plaid') = (plaid_environment IS NOT NULL))
);

CREATE TABLE bank_accounts (
    id TEXT PRIMARY KEY NOT NULL,
    connection_id TEXT NOT NULL REFERENCES bank_connections (id) ON DELETE CASCADE,
    account_id TEXT UNIQUE REFERENCES accounts (id) ON DELETE SET NULL,
    external_id TEXT NOT NULL,
    name TEXT NOT NULL,
    official_name TEXT,
    mask TEXT,
    kind TEXT NOT NULL CHECK (kind IN ('checking', 'savings', 'credit_card', 'loan', 'investment', 'other')),
    iso_currency_code TEXT,
    import_from TEXT,
    UNIQUE (connection_id, external_id)
);

CREATE VIEW account_view AS
SELECT
    a.id,
    a.name,
    a.account_type,
    b.connection_id,
    c.institution_name,
    b.mask
FROM accounts a
LEFT JOIN bank_accounts b ON b.account_id = a.id
LEFT JOIN bank_connections c ON c.id = b.connection_id;

CREATE VIEW transaction_view AS
SELECT
    t.rowid AS entry_order,
    t.id,
    t.date,
    t.description,
    t.merchant,
    t.amount_cents,
    t.status,
    t.category_id,
    t.category_hint,
    t.account_id,
    t.source,
    t.bank_account_id,
    t.external_id,
    t.transfer,
    t.transfer_counterpart_id,
    p.account_id AS transfer_counterpart_account_id,
    CASE
        WHEN b.id IS NOT NULL AND t.matched = 1 THEN 'matched'
        WHEN b.id IS NOT NULL THEN 'imported'
        WHEN t.source IN ('manual', 'demo') THEN 'manual'
        ELSE 'history'
    END AS ownership
FROM transactions t
LEFT JOIN transactions p ON p.id = t.transfer_counterpart_id
LEFT JOIN bank_accounts b ON b.id = t.bank_account_id AND b.account_id = t.account_id;
