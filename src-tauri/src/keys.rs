//! Ключи API в системном хранилище: Связка ключей, Диспетчер учётных данных Windows
//! или Secret Service в Linux.

use keyring::Entry;

use crate::{error::Error, provider::Provider};

fn entry(provider: Provider) -> keyring::Result<Entry> {
    Entry::new("DeepLomat", provider.name())
}

pub fn load(provider: Provider) -> Result<String, Error> {
    entry(provider)
        .and_then(|entry| entry.get_password())
        .map_err(|error| match error {
            keyring::Error::NoEntry => Error::settings(format!(
                "Нет ключа {}. Добавь его, чтобы переводить.",
                provider.name()
            )),
            other => Error::settings(format!("Система не отдала ключ: {other}")),
        })
}

pub fn save(provider: Provider, key: &str) -> Result<(), Error> {
    entry(provider)
        .and_then(|entry| entry.set_password(key))
        .map_err(|error| Error::settings(format!("Не получилось сохранить ключ: {error}")))
}

pub fn delete(provider: Provider) -> Result<(), Error> {
    match entry(provider).and_then(|entry| entry.delete_credential()) {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(Error::settings(format!(
            "Не получилось удалить ключ: {error}"
        ))),
    }
}
