//! Secrets live in the operating system's credential store, never in our files.

use crate::error::Result;

const SERVICE: &str = "EmberHost";

pub fn get(name: &str) -> Result<Option<String>> {
    match keyring::Entry::new(SERVICE, name)?.get_password() {
        Ok(s) => Ok(Some(s)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// An empty value removes the secret.
pub fn set(name: &str, value: &str) -> Result<()> {
    let e = keyring::Entry::new(SERVICE, name)?;
    if value.trim().is_empty() {
        return match e.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.into()),
        };
    }
    Ok(e.set_password(value.trim())?)
}
