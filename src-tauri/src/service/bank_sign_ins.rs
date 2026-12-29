use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use tokio::sync::Mutex as AsyncMutex;
use uuid::Uuid;

use crate::models::BankSignInStatus;
use crate::providers::StartedBankSignIn;

pub(super) enum BankSignInPurpose {
    NewBank,
    Repair { connection_id: String },
}

pub(super) struct BankSignIn {
    pub started: StartedBankSignIn,
    pub purpose: BankSignInPurpose,
    pub ended: OnceLock<BankSignInStatus>,
    pub checking: AsyncMutex<()>,
}

#[derive(Default)]
pub(super) struct BankSignIns {
    sign_ins: Mutex<HashMap<String, Arc<BankSignIn>>>,
}

impl BankSignIns {
    pub fn insert(&self, started: StartedBankSignIn, purpose: BankSignInPurpose) -> String {
        let id = Uuid::new_v4().to_string();
        let sign_in = BankSignIn {
            started,
            purpose,
            ended: OnceLock::new(),
            checking: AsyncMutex::new(()),
        };

        let mut sign_ins = self.lock();
        sign_ins.retain(|_, sign_in| !sign_in.started.has_expired());
        sign_ins.insert(id.clone(), Arc::new(sign_in));
        id
    }

    pub fn find(&self, id: &str) -> Option<Arc<BankSignIn>> {
        self.lock().get(id).cloned()
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Arc<BankSignIn>>> {
        self.sign_ins.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
