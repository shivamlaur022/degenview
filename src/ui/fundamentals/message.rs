//! What the service's errors say to a person.

use crate::i18n::tr;
use degenview_fundamentals::Error;

pub fn error(error: &Error) -> String {
    match error {
        Error::MissingCredentials(provider) => tr!(
            "Add your {provider} keys in Settings to load dividends and splits.",
            provider = provider
        ),
        Error::Unauthorized(provider) => tr!(
            "{provider} did not accept the saved keys.",
            provider = provider
        ),
        Error::Forbidden(provider) => tr!(
            "Your {provider} plan does not include this data.",
            provider = provider
        ),
        Error::RateLimited { provider, .. } => tr!(
            "{provider} is limiting requests. Trying again shortly.",
            provider = provider
        ),
        Error::Status { provider, status } => tr!(
            "{provider} answered with an error ({status}). Trying again shortly.",
            provider = provider,
            status = status
        ),
        Error::Network { provider, .. } => tr!(
            "{provider} could not be reached. Trying again shortly.",
            provider = provider
        ),
        Error::Malformed { provider, .. } => tr!(
            "{provider} sent an answer DegenView cannot read.",
            provider = provider
        ),
        Error::Cache(detail) => tr!("Could not use the local cache: {detail}", detail = detail),
    }
}
