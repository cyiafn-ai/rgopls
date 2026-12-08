//! What the server has told the editor: upstream's `integration.State`.

use json::Value;

/// A message the server logged or showed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    /// The level: 1 is an error, 2 a warning, 3 information, 4 a log.
    pub level: i64,
    /// The text.
    pub message: String,
}

/// The diagnostics of one file, as the server last published them.
#[derive(Clone, Debug)]
struct Published {
    uri: String,
    /// The parameters of the notification.
    params: Value<'static>,
}

/// A piece of work the server reports progress on.
#[derive(Clone, Debug)]
struct Work {
    /// The token, as the JSON it was written as.
    token: String,
    title: String,
}

/// How often work with one title began and ended.
#[derive(Clone, Debug)]
struct Count {
    title: String,
    started: u64,
    completed: u64,
}

impl Count {
    const fn started(&mut self) -> &mut u64 {
        &mut self.started
    }

    const fn completed(&mut self) -> &mut u64 {
        &mut self.completed
    }
}

/// Everything the server has sent that a test may ask about.
#[derive(Clone, Debug, Default)]
pub struct State {
    published: Vec<Published>,
    logs: Vec<Notice>,
    shown: Vec<Notice>,
    documents: Vec<Value<'static>>,
    work: Vec<Work>,
    counts: Vec<Count>,
}

/// A member of an object as text, empty when it is not there or no string.
fn text<'a>(value: &'a Value<'_>, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// The `type` and `message` of a log or show message notification.
fn notice(params: &Value<'_>) -> Notice {
    Notice {
        level: params
            .get("type")
            .and_then(Value::as_i64)
            .unwrap_or_default(),
        message: text(params, "message").to_owned(),
    }
}

impl State {
    /// Takes in a notification or a call of the server.
    pub(crate) fn note(&mut self, method: &str, params: &Value<'_>) {
        match method {
            "textDocument/publishDiagnostics" => {
                let uri = text(params, "uri");
                self.published.retain(|published| published.uri != uri);
                self.published.push(Published {
                    uri: uri.to_owned(),
                    params: params.clone().into_owned(),
                });
            }
            "window/logMessage" => self.logs.push(notice(params)),
            "window/showMessage" => self.shown.push(notice(params)),
            "window/showDocument" => self.documents.push(params.clone().into_owned()),
            "$/progress" => self.progress(params),
            _ => {}
        }
    }

    /// Takes in a `$/progress` notification. Work that ends has the title
    /// it began with, and work that never began is not counted.
    fn progress(&mut self, params: &Value<'_>) {
        let token = params.get("token").map_or_default(json::to_string);
        let value = params.get("value").unwrap_or(&Value::Null);
        match text(value, "kind") {
            "begin" => {
                let title = text(value, "title").to_owned();
                self.count(&title, Count::started);
                self.work.retain(|work| work.token != token);
                self.work.push(Work { token, title });
            }
            "end" => {
                let known = self.work.iter().find(|work| work.token == token);
                if let Some(title) = known.map(|work| work.title.clone()) {
                    self.count(&title, Count::completed);
                }
            }
            // A report: the work goes on.
            _ => {}
        }
    }

    /// Adds one to a count of the work titled `title`.
    fn count(&mut self, title: &str, which: fn(&mut Count) -> &mut u64) {
        let known = self.counts.iter().position(|count| count.title == title);
        if known.is_none() {
            self.counts.push(Count {
                title: title.to_owned(),
                started: 0,
                completed: 0,
            });
        }
        let found = self.counts.iter_mut().find(|count| count.title == title);
        if let Some(count) = found {
            *which(count) += 1;
        }
    }

    /// How often work with the title `title` has begun.
    #[must_use]
    pub fn started(&self, title: &str) -> u64 {
        let count = self.counts.iter().find(|count| count.title == title);
        count.map_or(0, |count| count.started)
    }

    /// How often work with the title `title` has ended.
    #[must_use]
    pub fn completed(&self, title: &str) -> u64 {
        let count = self.counts.iter().find(|count| count.title == title);
        count.map_or(0, |count| count.completed)
    }

    /// The parameters of the last `textDocument/publishDiagnostics` for
    /// each file, with the URI of the file.
    pub fn published(&self) -> impl Iterator<Item = (&str, &Value<'static>)> {
        self.published
            .iter()
            .map(|published| (published.uri.as_str(), &published.params))
    }

    /// What the server logged with `window/logMessage`.
    #[must_use]
    pub fn logs(&self) -> &[Notice] {
        &self.logs
    }

    /// What the server showed with `window/showMessage`.
    #[must_use]
    pub fn shown_messages(&self) -> &[Notice] {
        &self.shown
    }

    /// The parameters of each `window/showDocument` call.
    #[must_use]
    pub fn shown_documents(&self) -> &[Value<'static>] {
        &self.documents
    }
}
