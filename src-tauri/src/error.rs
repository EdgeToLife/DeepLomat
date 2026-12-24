//! Ошибка, которую увидит человек: готовый текст и вид, по которому окно решает,
//! какую кнопку показать рядом.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Лечится в настройках: нет ключа, пропала модель, кончился лимит.
    Settings,
    /// Может пройти само: сеть, перегрузка, странный ответ.
    Retry,
    /// Дело в самом тексте.
    Text,
}

#[derive(Clone, Debug, Serialize)]
pub struct Error {
    pub kind: Kind,
    pub message: String,
}

impl Error {
    pub fn settings(message: impl Into<String>) -> Self {
        Self {
            kind: Kind::Settings,
            message: message.into(),
        }
    }

    pub fn retry(message: impl Into<String>) -> Self {
        Self {
            kind: Kind::Retry,
            message: message.into(),
        }
    }

    pub fn text(message: impl Into<String>) -> Self {
        Self {
            kind: Kind::Text,
            message: message.into(),
        }
    }
}
