CREATE TABLE categories (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL COLLATE NOCASE UNIQUE
);

CREATE TABLE monthly_income_plans (
    month TEXT PRIMARY KEY NOT NULL,
    amount_cents INTEGER NOT NULL CHECK (amount_cents >= 0)
);

CREATE TABLE category_plans (
    month TEXT NOT NULL,
    category_id TEXT NOT NULL REFERENCES categories (id) ON DELETE CASCADE,
    amount_cents INTEGER NOT NULL CHECK (amount_cents >= 0),
    PRIMARY KEY (month, category_id)
);

CREATE TABLE transactions (
    id TEXT PRIMARY KEY NOT NULL,
    date TEXT NOT NULL,
    description TEXT NOT NULL,
    merchant TEXT,
    amount_cents INTEGER NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('expense', 'income', 'refund')),
    status TEXT NOT NULL CHECK (status IN ('posted', 'pending')),
    category_id TEXT REFERENCES categories (id) ON DELETE SET NULL,
    category_hint TEXT,
    account_label TEXT NOT NULL,
    source TEXT NOT NULL CHECK (source IN ('manual', 'plaid', 'demo'))
);

CREATE INDEX transactions_date_idx ON transactions (date);
CREATE INDEX transactions_category_idx ON transactions (category_id);

CREATE TABLE settings (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);

CREATE TABLE bank_connections (
    id TEXT PRIMARY KEY NOT NULL,
    plaid_item_id TEXT NOT NULL UNIQUE,
    plaid_environment TEXT NOT NULL CHECK (plaid_environment IN ('sandbox', 'production')),
    institution_id TEXT,
    institution_name TEXT,
    status TEXT NOT NULL CHECK (status IN ('connected', 'reconnect_required')),
    sync_cursor TEXT,
    created_at TEXT NOT NULL,
    last_synced_at TEXT
);

CREATE TABLE bank_accounts (
    id TEXT PRIMARY KEY NOT NULL,
    connection_id TEXT NOT NULL REFERENCES bank_connections (id) ON DELETE CASCADE,
    plaid_account_id TEXT NOT NULL,
    name TEXT NOT NULL,
    official_name TEXT,
    mask TEXT,
    account_type TEXT NOT NULL CHECK (account_type IN ('depository', 'credit', 'loan', 'investment', 'other')),
    subtype TEXT,
    current_balance_cents INTEGER,
    available_balance_cents INTEGER,
    limit_cents INTEGER,
    iso_currency_code TEXT,
    UNIQUE (connection_id, plaid_account_id)
);
