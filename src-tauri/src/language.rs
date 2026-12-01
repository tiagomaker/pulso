//! The interface language, for the texts the system draws: tray, notifications and folder picker.
//! The window translates its own texts in `src/ui/i18n.js`.

use serde_json::{json, Map, Value};

/// The preference that holds the language.
pub const KEY: &str = "language";
/// The languages Pulso offers; the first one is the default.
const OFFERED: [&str; 2] = ["en", "pt-BR"];

pub struct Words {
    pub open: &'static str,
    pub pinned: &'static str,
    pub taskbar: &'static str,
    pub quit: &'static str,
    pub waiting: &'static str,
    pub done: &'static str,
    pub error: &'static str,
    one_waiting: &'static str,
    many_waiting: &'static str,
    pub pick_folder: &'static str,
}

const ENGLISH: Words = Words {
    open: "Open Pulso",
    pinned: "Always on top",
    taskbar: "Taskbar mode",
    quit: "Quit Pulso",
    waiting: "Session waiting",
    done: "Response complete",
    error: "The session hit an error",
    one_waiting: "session waiting",
    many_waiting: "sessions waiting",
    pick_folder: "Choose the folder with your AI sessions",
};

const PORTUGUESE: Words = Words {
    open: "Abrir o Pulso",
    pinned: "Sempre no topo",
    taskbar: "Modo barra de tarefas",
    quit: "Sair do Pulso",
    waiting: "Sessão aguardando",
    done: "Resposta concluída",
    error: "A sessão encontrou um erro",
    one_waiting: "sessão aguardando",
    many_waiting: "sessões aguardando",
    pick_folder: "Escolha a pasta com as conversas da IA",
};

pub fn default() -> Value {
    json!(OFFERED[0])
}

/// The value to store, or `None` for a language Pulso does not offer.
pub fn valid(value: &Value) -> Option<Value> {
    value
        .as_str()
        .filter(|id| OFFERED.contains(id))
        .map(|id| json!(id))
}

pub fn words(preferences: &Map<String, Value>) -> &'static Words {
    match preferences.get(KEY).and_then(Value::as_str) {
        Some("pt-BR") => &PORTUGUESE,
        _ => &ENGLISH,
    }
}

pub fn tray_tooltip(words: &Words, waiting: usize) -> String {
    match waiting {
        0 => "Pulso".to_string(),
        1 => format!("Pulso · 1 {}", words.one_waiting),
        count => format!("Pulso · {count} {}", words.many_waiting),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Map};

    #[test]
    fn accepts_only_offered_languages() {
        assert_eq!(super::valid(&json!("pt-BR")), Some(json!("pt-BR")));
        assert_eq!(super::valid(&json!("en")), Some(json!("en")));
        assert_eq!(super::valid(&json!("fr")), None);
        assert_eq!(super::valid(&json!(true)), None);
    }

    #[test]
    fn tray_tooltip_follows_the_language() {
        let mut preferences = Map::new();
        let english = super::words(&preferences);
        assert_eq!(super::tray_tooltip(english, 0), "Pulso");
        assert_eq!(super::tray_tooltip(english, 1), "Pulso · 1 session waiting");
        preferences.insert(super::KEY.into(), json!("pt-BR"));
        let portuguese = super::words(&preferences);
        assert_eq!(
            super::tray_tooltip(portuguese, 2),
            "Pulso · 2 sessões aguardando"
        );
    }
}
