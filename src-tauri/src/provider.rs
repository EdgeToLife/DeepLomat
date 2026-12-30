//! Кто переводит: Gemini, OpenAI, Claude или Ollama.
//!
//! Все четверо делают одно и то же: получают инструкцию, текст и JSON-схему ответа,
//! а возвращают JSON по этой схеме. Отличаются адрес, заголовки и форма запроса.
//! Чтобы добавить нового, допиши вариант в `Provider`: компилятор сам покажет,
//! какие `match` надо дополнить.

use std::time::Duration;

use reqwest::{RequestBuilder, StatusCode};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::error::Error;

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    #[default]
    Gemini,
    OpenAi,
    Claude,
    Ollama,
}

impl Provider {
    pub fn name(self) -> &'static str {
        match self {
            Self::Gemini => "Gemini",
            Self::OpenAi => "OpenAI",
            Self::Claude => "Claude",
            Self::Ollama => "Ollama",
        }
    }

    pub fn needs_key(self) -> bool {
        self != Self::Ollama
    }

    /// Быстрая и дешёвая модель: для перевода её хватает.
    /// У Ollama модели у каждого свои, поэтому там умолчания нет.
    pub fn default_model(self) -> &'static str {
        match self {
            Self::Gemini => "gemini-3.5-flash-lite",
            Self::OpenAi => "gpt-6-luna",
            Self::Claude => "claude-haiku-5-5",
            Self::Ollama => "",
        }
    }

    pub fn default_base(self) -> &'static str {
        match self {
            Self::Gemini => "https://generativelanguage.googleapis.com",
            Self::OpenAi => "https://api.openai.com",
            Self::Claude => "https://api.anthropic.com",
            Self::Ollama => "http://localhost:11434",
        }
    }

    /// Где взять ключ (а для Ollama — саму программу).
    pub fn key_page(self) -> &'static str {
        match self {
            Self::Gemini => "https://aistudio.google.com/apikey",
            Self::OpenAi => "https://platform.openai.com/api-keys",
            Self::Claude => "https://platform.claude.com/settings/keys",
            Self::Ollama => "https://ollama.com/download",
        }
    }
}

/// Паузы перед повторами, если сервис перегружен, мс.
const RETRY_PAUSES: [u64; 3] = [500, 1500, 3000];

/// Один вопрос к ИИ.
pub struct Prompt<'a> {
    pub system: &'a str,
    pub input: String,
    pub schema: Value,
}

/// Подключение к выбранному ИИ.
pub struct Client {
    pub http: reqwest::Client,
    pub provider: Provider,
    /// Корень API без косой черты на конце.
    pub base: String,
    pub key: String,
    pub model: String,
}

impl Client {
    /// Задаёт вопрос и разбирает ответ в `T`.
    pub async fn ask<T: DeserializeOwned>(&self, prompt: &Prompt<'_>) -> Result<T, Error> {
        let (path, body) = self.request(prompt);
        let timeout = match self.provider {
            // Локальная модель первый раз ещё и грузится в память.
            Provider::Ollama => Duration::from_secs(300),
            _ => Duration::from_secs(120),
        };
        let request = self
            .http
            .post(format!("{}{path}", self.base))
            .timeout(timeout);
        let answer = self.send(request.json(&body)).await?;
        parse(&self.text(&answer)?).ok_or_else(|| self.nonsense())
    }

    /// Модели, которые умеют переводить. Заодно это проверка ключа.
    pub async fn models(&self) -> Result<Vec<String>, Error> {
        let path = match self.provider {
            Provider::Gemini => "/v1beta/models?pageSize=1000",
            Provider::OpenAi => "/v1/models",
            Provider::Claude => "/v1/models?limit=1000",
            Provider::Ollama => "/api/tags",
        };
        let request = self.http.get(format!("{}{path}", self.base));
        let answer = self.send(request.timeout(Duration::from_secs(20))).await?;
        Ok(self.model_names(&answer))
    }

    fn request(&self, prompt: &Prompt<'_>) -> (String, Value) {
        let Prompt {
            system,
            input,
            schema,
        } = prompt;
        let model = &self.model;
        match self.provider {
            Provider::Gemini => {
                let mut config = json!({
                    "responseMimeType": "application/json",
                    "responseJsonSchema": schema,
                });
                // Flash-Lite и так почти не раздумывает, а серия 2.5 этой настройки не знает.
                if !model.contains("flash-lite") && !model.starts_with("gemini-2") {
                    config["thinkingConfig"] = json!({ "thinkingLevel": "low" });
                }
                let body = json!({
                    "systemInstruction": { "parts": [{ "text": system }] },
                    "contents": [{ "role": "user", "parts": [{ "text": input }] }],
                    "generationConfig": config,
                });
                (format!("/v1beta/models/{model}:generateContent"), body)
            }
            Provider::OpenAi => {
                // Старшие модели совсем без раздумий работать не умеют.
                let light = model.contains("luna") || model.contains("terra");
                let body = json!({
                    "model": model,
                    "instructions": system,
                    "input": input,
                    "reasoning": { "effort": if light { "none" } else { "low" } },
                    "text": { "format": {
                        "type": "json_schema", "name": "answer", "strict": true, "schema": schema,
                    } },
                    "store": false,
                });
                ("/v1/responses".into(), body)
            }
            Provider::Claude => {
                let body = json!({
                    "model": model,
                    "max_tokens": 32_000,
                    "system": system,
                    "messages": [{ "role": "user", "content": input }],
                    "output_config": {
                        "effort": "low",
                        "format": { "type": "json_schema", "schema": schema },
                    },
                });
                ("/v1/messages".into(), body)
            }
            Provider::Ollama => {
                let body = json!({
                    "model": model,
                    "messages": [
                        { "role": "system", "content": system },
                        { "role": "user", "content": input },
                    ],
                    "format": schema,
                    "think": false,
                    "stream": false,
                    "options": { "temperature": 0.2, "num_ctx": context_size(input) },
                });
                ("/api/chat".into(), body)
            }
        }
    }

    async fn send(&self, request: RequestBuilder) -> Result<Value, Error> {
        let request = match self.provider {
            Provider::Gemini => request.header("x-goog-api-key", &self.key),
            Provider::OpenAi => request.bearer_auth(&self.key),
            Provider::Claude => request
                .header("x-api-key", &self.key)
                .header("anthropic-version", "2026-10-21"),
            Provider::Ollama => request,
        };
        let mut pauses = RETRY_PAUSES.into_iter();
        loop {
            let attempt = request.try_clone().expect("тело запроса — обычный JSON");
            let response = attempt.send().await.map_err(|e| self.network_error(&e))?;
            let status = response.status();
            let body = response.text().await.map_err(|e| self.network_error(&e))?;
            if status.is_success() {
                return serde_json::from_str(&body).map_err(|_| self.nonsense());
            }
            // Перегрузка (503 и родня) обычно проходит за секунду: повторяем сами.
            match pauses.next() {
                Some(pause) if status.is_server_error() => {
                    tokio::time::sleep(Duration::from_millis(pause)).await;
                }
                _ => return Err(self.http_error(status, &body)),
            }
        }
    }

    /// Достаёт из ответа текст модели.
    fn text(&self, answer: &Value) -> Result<String, Error> {
        let (text, cut) = match self.provider {
            Provider::Gemini => {
                let candidate = &answer["candidates"][0];
                let text = join(&candidate["content"]["parts"], |part| {
                    part["thought"] != true
                });
                (text, candidate["finishReason"] == "MAX_TOKENS")
            }
            Provider::OpenAi => {
                let message = answer["output"].as_array().into_iter().flatten();
                let text = message
                    .filter(|item| item["type"] == "message")
                    .map(|item| join(&item["content"], |part| part["type"] == "output_text"))
                    .collect();
                (
                    text,
                    answer["incomplete_details"]["reason"] == "max_output_tokens",
                )
            }
            Provider::Claude => {
                let text = join(&answer["content"], |block| block["type"] == "text");
                (text, answer["stop_reason"] == "max_tokens")
            }
            Provider::Ollama => {
                let text = answer["message"]["content"].as_str().unwrap_or_default();
                (text.to_owned(), answer["done_reason"] == "length")
            }
        };
        if cut {
            return Err(Error::text(
                "Текст слишком длинный для одного раза. Переведи его по частям.",
            ));
        }
        if text.trim().is_empty() {
            return Err(Error::settings(format!(
                "{} отказался переводить этот текст. Попробуй другой ИИ.",
                self.provider.name()
            )));
        }
        Ok(text)
    }

    fn model_names(&self, answer: &Value) -> Vec<String> {
        let list = match self.provider {
            Provider::Gemini | Provider::Ollama => &answer["models"],
            Provider::OpenAi | Provider::Claude => &answer["data"],
        };
        let mut names: Vec<String> = list
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|model| match self.provider {
                Provider::Gemini => {
                    let name = model["name"].as_str()?.strip_prefix("models/")?;
                    let methods = model["supportedGenerationMethods"].as_array()?;
                    let talks = methods.iter().any(|method| method == "generateContent");
                    (talks && name.starts_with("gemini-") && is_text_model(name)).then_some(name)
                }
                Provider::OpenAi => {
                    let name = model["id"].as_str()?;
                    (name.starts_with("gpt-") && is_text_model(name)).then_some(name)
                }
                Provider::Claude => {
                    let can = &model["capabilities"];
                    let fits = can["structured_outputs"]["supported"] == true
                        && can["effort"]["low"]["supported"] == true;
                    model["id"].as_str().filter(|_| fits)
                }
                Provider::Ollama => model["name"].as_str(),
            })
            .map(str::to_owned)
            .collect();
        // Claude и Ollama сами отдают новые первыми.
        if matches!(self.provider, Provider::Gemini | Provider::OpenAi) {
            names.sort_by(|a, b| b.cmp(a));
        }
        names
    }

    fn network_error(&self, error: &reqwest::Error) -> Error {
        let name = self.provider.name();
        if self.provider == Provider::Ollama && error.is_connect() {
            return Error::settings(format!(
                "Ollama не отвечает по адресу {}. Запусти её или поправь адрес.",
                self.base
            ));
        }
        if error.is_timeout() {
            return Error::retry(format!("{name} не ответил вовремя. Попробуй ещё раз."));
        }
        Error::retry(format!(
            "Нет связи с {name}. Проверь интернет и попробуй ещё раз."
        ))
    }

    fn http_error(&self, status: StatusCode, body: &str) -> Error {
        let name = self.provider.name();
        let answer: Value = serde_json::from_str(body).unwrap_or_default();
        // Ollama кладёт текст прямо в error, остальные — в error.message.
        let error = &answer["error"];
        let reason = error["message"]
            .as_str()
            .or(error.as_str())
            .unwrap_or_default()
            .trim();

        if status == StatusCode::UNAUTHORIZED || reason.contains("API key not valid") {
            return Error::settings(format!(
                "{name} не принял ключ. Проверь, что он скопирован целиком."
            ));
        }
        // У новых аккаунтов OpenAI и Claude баланс API пустой, даже если есть подписка.
        if body.contains("insufficient_quota") || reason.contains("credit balance") {
            return Error::settings(format!(
                "На балансе {name} API пусто. Пополни его или переключись на другой ИИ."
            ));
        }
        match status.as_u16() {
            404 => Error::settings(format!(
                "Модель «{}» недоступна. Выбери другую.",
                self.model
            )),
            // Google пишет в ответе, какой именно лимит кончился.
            429 if body.contains("PerDay") => Error::settings(format!(
                "Дневной лимит {name} исчерпан. Выбери другую модель или другой ИИ."
            )),
            429 => Error::retry(format!(
                "Слишком много запросов к {name}. Подожди минуту и попробуй ещё раз."
            )),
            500.. => Error::retry(format!(
                "{name} перегружен, несколько попыток подряд не прошли (ошибка {}). Это на его стороне: попробуй чуть позже или выбери другую модель в настройках.",
                status.as_u16()
            )),
            code => Error::retry(format!("{name} ответил ошибкой {code}. {reason}")),
        }
    }

    fn nonsense(&self) -> Error {
        Error::retry(format!(
            "{} ответил не по форме. Попробуй ещё раз.",
            self.provider.name()
        ))
    }
}

/// Склеивает текст подходящих кусков ответа.
fn join(blocks: &Value, keep: impl Fn(&Value) -> bool) -> String {
    let blocks = blocks.as_array().into_iter().flatten();
    blocks
        .filter(|block| keep(block))
        .filter_map(|block| block["text"].as_str())
        .collect()
}

/// Локальные модели иногда заворачивают JSON в ```: берём то, что внутри фигурных скобок.
fn parse<T: DeserializeOwned>(text: &str) -> Option<T> {
    let json = text.get(text.find('{')?..=text.rfind('}')?)?;
    serde_json::from_str(json).ok()
}

/// Отсеивает модели для картинок и звука, а заодно датированные копии вроде gpt-5.4-2026-03-05.
fn is_text_model(name: &str) -> bool {
    const OTHER: [&str; 13] = [
        "image",
        "tts",
        "live",
        "audio",
        "realtime",
        "transcribe",
        "embedding",
        "robotics",
        "computer",
        "search",
        "codex",
        "omni",
        "-20",
    ];
    !OTHER.iter().any(|word| name.contains(word))
}

/// Ollama молча обрезает то, что не влезло в окно, поэтому окно подбираем под текст.
/// Степень двойки — чтобы модель не перезагружалась из-за каждой лишней строчки.
fn context_size(input: &str) -> usize {
    (2048 + input.chars().count() * 3 / 2)
        .next_power_of_two()
        .clamp(4096, 32_768)
}

/// Поддельная Ollama для тестов: отвечает по списку и возвращает тела запросов.
#[cfg(test)]
pub fn fake(replies: Vec<(u16, String)>) -> (Client, std::thread::JoinHandle<Vec<String>>) {
    use std::io::{BufRead, BufReader, Read, Write};

    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let client = Client {
        http: reqwest::Client::builder().no_proxy().build().unwrap(),
        provider: Provider::Ollama,
        base: format!("http://{}", server.local_addr().unwrap()),
        key: String::new(),
        model: "test".into(),
    };
    let asked = std::thread::spawn(move || {
        let answer = |(status, reply): (u16, String)| {
            let mut stream = BufReader::new(server.accept().unwrap().0);
            let mut length = 0;
            loop {
                let mut line = String::new();
                stream.read_line(&mut line).unwrap();
                if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
                if line.trim().is_empty() {
                    break;
                }
            }
            let mut body = vec![0; length];
            stream.read_exact(&mut body).unwrap();
            let head = format!(
                "HTTP/1.1 {status} X\r\nconnection: close\r\ncontent-length: {}",
                reply.len()
            );
            write!(stream.get_mut(), "{head}\r\n\r\n{reply}").unwrap();
            String::from_utf8(body).unwrap()
        };
        replies.into_iter().map(answer).collect()
    });
    (client, asked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Kind;

    fn client(provider: Provider) -> Client {
        Client {
            http: reqwest::Client::new(),
            provider,
            base: provider.default_base().into(),
            key: "ключ".into(),
            model: provider.default_model().into(),
        }
    }

    #[test]
    fn text_is_found_in_every_answer_format() {
        let answers = [
            (
                Provider::Gemini,
                json!({ "candidates": [{ "finishReason": "STOP", "content": { "parts": [
                    { "text": "мысли", "thought": true }, { "text": "{\"a\":" }, { "text": "1}" },
                ] } }] }),
            ),
            (
                Provider::OpenAi,
                json!({ "status": "completed", "incomplete_details": null, "output": [
                    { "type": "reasoning", "summary": [] },
                    { "type": "message", "content": [{ "type": "output_text", "text": "{\"a\":1}" }] },
                ] }),
            ),
            (
                Provider::Claude,
                json!({ "stop_reason": "end_turn", "content": [
                    { "type": "thinking", "thinking": "мысли" },
                    { "type": "text", "text": "{\"a\":1}" },
                ] }),
            ),
            (
                Provider::Ollama,
                json!({ "done_reason": "stop", "message": { "content": "{\"a\":1}" } }),
            ),
        ];
        for (provider, answer) in answers {
            assert_eq!(
                client(provider).text(&answer).unwrap(),
                "{\"a\":1}",
                "{provider:?}"
            );
        }
    }

    #[test]
    fn cut_answer_is_an_error() {
        let answers = [
            (
                Provider::Gemini,
                json!({ "candidates": [{ "finishReason": "MAX_TOKENS", "content": { "parts": [{ "text": "{" }] } }] }),
            ),
            (
                Provider::OpenAi,
                json!({ "status": "incomplete", "incomplete_details": { "reason": "max_output_tokens" }, "output": [] }),
            ),
            (
                Provider::Claude,
                json!({ "stop_reason": "max_tokens", "content": [] }),
            ),
            (
                Provider::Ollama,
                json!({ "done_reason": "length", "message": { "content": "{" } }),
            ),
        ];
        for (provider, answer) in answers {
            assert_eq!(
                client(provider).text(&answer).unwrap_err().kind,
                Kind::Text,
                "{provider:?}"
            );
        }
    }

    #[test]
    fn refusal_is_an_error() {
        let answer = json!({ "promptFeedback": { "blockReason": "PROHIBITED_CONTENT" } });
        let error = client(Provider::Gemini).text(&answer).unwrap_err();
        assert!(error.message.contains("отказался"));
    }

    #[test]
    fn json_is_found_inside_a_code_fence() {
        let value: Value = parse("```json\n{\"a\": \"}{\"}\n```").unwrap();
        assert_eq!(value["a"], "}{");
        assert!(parse::<Value>("извини, не могу").is_none());
    }

    #[test]
    fn model_lists_are_filtered() {
        let gemini = json!({ "models": [
            { "name": "models/gemini-3.5-flash-lite", "supportedGenerationMethods": ["generateContent"] },
            { "name": "models/gemini-3.8-flash", "supportedGenerationMethods": ["generateContent"] },
            { "name": "models/gemini-3.8-flash-lite-tts", "supportedGenerationMethods": ["generateContent"] },
            { "name": "models/gemini-embedding-2", "supportedGenerationMethods": ["embedContent"] },
        ] });
        assert_eq!(
            client(Provider::Gemini).model_names(&gemini),
            ["gemini-3.8-flash", "gemini-3.5-flash-lite"]
        );

        let openai = json!({ "data": [
            { "id": "gpt-6-luna" }, { "id": "gpt-6.3-astra" }, { "id": "gpt-5.4-2026-03-05" },
            { "id": "text-embedding-3-small" }, { "id": "gpt-realtime-2" },
        ] });
        assert_eq!(
            client(Provider::OpenAi).model_names(&openai),
            ["gpt-6.3-astra", "gpt-6-luna"]
        );

        let yes = json!({ "structured_outputs": { "supported": true }, "effort": { "low": { "supported": true } } });
        let no = json!({ "structured_outputs": { "supported": true }, "effort": { "low": { "supported": false } } });
        let claude = json!({ "data": [
            { "id": "claude-opus-5-6", "capabilities": yes }, { "id": "claude-haiku-5-5", "capabilities": yes },
            { "id": "claude-haiku-4-5", "capabilities": no },
        ] });
        assert_eq!(
            client(Provider::Claude).model_names(&claude),
            ["claude-opus-5-6", "claude-haiku-5-5"]
        );
    }

    #[test]
    fn http_errors_say_what_to_do() {
        let cases = [
            (
                Provider::Claude,
                401,
                r#"{"error":{"message":"invalid x-api-key"}}"#,
                "не принял ключ",
            ),
            (
                Provider::Gemini,
                400,
                r#"{"error":{"message":"API key not valid. Please pass a valid API key."}}"#,
                "не принял ключ",
            ),
            (
                Provider::OpenAi,
                429,
                r#"{"error":{"message":"You exceeded your current quota","code":"insufficient_quota"}}"#,
                "пусто",
            ),
            (
                Provider::Claude,
                400,
                r#"{"error":{"message":"Your credit balance is too low"}}"#,
                "пусто",
            ),
            (
                Provider::Gemini,
                429,
                r#"{"error":{"details":[{"violations":[{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"}]}]}}"#,
                "Дневной лимит",
            ),
            (Provider::Gemini, 429, "{}", "Подожди минуту"),
            (
                Provider::Ollama,
                404,
                r#"{"error":"model 'x' not found"}"#,
                "недоступна",
            ),
            (Provider::Claude, 529, "", "перегружен"),
            (
                Provider::OpenAi,
                403,
                r#"{"error":{"message":"Country not supported"}}"#,
                "Country not supported",
            ),
        ];
        for (provider, status, body, expected) in cases {
            let status = StatusCode::from_u16(status).unwrap();
            let message = client(provider).http_error(status, body).message;
            assert!(
                message.contains(expected),
                "{provider:?} {status}: {message}"
            );
        }
    }
}
