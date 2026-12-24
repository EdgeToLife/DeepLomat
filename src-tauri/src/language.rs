//! Языки: код, название для окна и название для ИИ.

use serde::Serialize;

#[derive(Clone, Copy, Serialize)]
pub struct Language {
    pub code: &'static str,
    pub name: &'static str,
    #[serde(skip)]
    english: &'static str,
}

const fn language(code: &'static str, name: &'static str, english: &'static str) -> Language {
    Language {
        code,
        name,
        english,
    }
}

/// Первыми идут те, что нужны чаще всего, дальше по алфавиту.
pub const ALL: &[Language] = &[
    language("ru", "Русский", "Russian"),
    language("uk", "Украинский", "Ukrainian"),
    language("en", "Английский", "English"),
    language("az", "Азербайджанский", "Azerbaijani"),
    language("ar", "Арабский", "Arabic"),
    language("hy", "Армянский", "Armenian"),
    language("be", "Белорусский", "Belarusian"),
    language("bg", "Болгарский", "Bulgarian"),
    language("hu", "Венгерский", "Hungarian"),
    language("vi", "Вьетнамский", "Vietnamese"),
    language("el", "Греческий", "Greek"),
    language("ka", "Грузинский", "Georgian"),
    language("da", "Датский", "Danish"),
    language("he", "Иврит", "Hebrew"),
    language("id", "Индонезийский", "Indonesian"),
    language("es", "Испанский", "Spanish"),
    language("it", "Итальянский", "Italian"),
    language("kk", "Казахский", "Kazakh"),
    language("zh", "Китайский", "Chinese (Simplified)"),
    language("ko", "Корейский", "Korean"),
    language("lv", "Латышский", "Latvian"),
    language("lt", "Литовский", "Lithuanian"),
    language("de", "Немецкий", "German"),
    language("nl", "Нидерландский", "Dutch"),
    language("no", "Норвежский", "Norwegian"),
    language("pl", "Польский", "Polish"),
    language("pt", "Португальский", "Portuguese"),
    language("ro", "Румынский", "Romanian"),
    language("sr", "Сербский", "Serbian"),
    language("sk", "Словацкий", "Slovak"),
    language("sl", "Словенский", "Slovenian"),
    language("th", "Тайский", "Thai"),
    language("tr", "Турецкий", "Turkish"),
    language("fi", "Финский", "Finnish"),
    language("fr", "Французский", "French"),
    language("hi", "Хинди", "Hindi"),
    language("hr", "Хорватский", "Croatian"),
    language("cs", "Чешский", "Czech"),
    language("sv", "Шведский", "Swedish"),
    language("et", "Эстонский", "Estonian"),
    language("ja", "Японский", "Japanese"),
];

/// Название для ИИ. Незнакомый код (или "auto") отдаём как есть.
pub fn english(code: &str) -> &str {
    ALL.iter()
        .find(|language| language.code == code)
        .map_or(code, |language| language.english)
}
