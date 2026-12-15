mod banks;
mod credentials;
#[cfg(test)]
pub(in crate::service) mod fake;
mod settings;
mod sync;

pub(super) use banks::PlaidBanks;
pub use credentials::PlaidCredentialSource;
pub use settings::PlaidSettingsService;

use crate::clients::plaid::PlaidError;
use crate::error::AppError;

const COUNTRY_CODES: [&str; 1] = ["US"];

fn plaid_error(error: PlaidError) -> AppError {
    eprintln!("{error}");

    if error.is_invalid_api_keys() {
        return AppError::new(
            "Plaid didn't accept these keys. Check the client ID, and that the secret matches the selected environment.",
        );
    }

    match error {
        PlaidError::Api(api_error) => api_error.display_message.map_or_else(
            || AppError::new("Plaid couldn't complete the request. Try again in a moment."),
            AppError::new,
        ),
        PlaidError::Transport(_) => {
            AppError::new("Couldn't reach Plaid. Check your internet connection and try again.")
        }
        PlaidError::UnexpectedResponse(_) => {
            AppError::new("Plaid sent a response Kauri didn't understand. Try again in a moment.")
        }
    }
}

fn country_codes() -> Vec<String> {
    COUNTRY_CODES.map(String::from).to_vec()
}
