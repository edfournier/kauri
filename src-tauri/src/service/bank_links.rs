use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use tokio::sync::Mutex as AsyncMutex;
use uuid::Uuid;

use crate::models::BankLinkProgress;
use crate::providers::StartedBankLink;

pub(super) struct BankLinkSession {
    pub link: StartedBankLink,
    /// How the link ended, kept until it expires so a late check or cancel still gets the result.
    pub ended: OnceLock<BankLinkProgress>,
    /// Held while checking, so only one check can connect the bank.
    pub checking: AsyncMutex<()>,
}

/// The bank sign-ins in progress. They only live in memory: closing Kauri abandons them.
#[derive(Default)]
pub(super) struct BankLinkSessions {
    sessions: Mutex<HashMap<String, Arc<BankLinkSession>>>,
}

impl BankLinkSessions {
    pub fn insert(&self, link: StartedBankLink) -> String {
        let id = Uuid::new_v4().to_string();
        let session = BankLinkSession {
            link,
            ended: OnceLock::new(),
            checking: AsyncMutex::new(()),
        };

        let mut sessions = self.lock();
        sessions.retain(|_, session| !session.link.has_expired());
        sessions.insert(id.clone(), Arc::new(session));
        id
    }

    pub fn find(&self, id: &str) -> Option<Arc<BankLinkSession>> {
        self.lock().get(id).cloned()
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Arc<BankLinkSession>>> {
        self.sessions.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
