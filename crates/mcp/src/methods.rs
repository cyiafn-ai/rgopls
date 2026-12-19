//! The methods a client may send, and what of a call is checked
//! before a session answers it: the SDK's `serverMethodInfos` with its
//! `checkRequest`, and its `validateRequestMeta`.

use gosyntax::literal::quote;
use json::Value;
use jsonrpc::Message;

use crate::session::{Fault, INVALID_PARAMS, VERSIONS};

/// A method a client may send, as the SDK's `serverMethodInfos` has it.
struct Method {
    name: &'static str,
    kind: Kind,
}

/// Whether a method is a call or a notification, and whether it may
/// come without parameters.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A call that needs parameters.
    Call,
    /// A call that may come without them.
    BareCall,
    /// A notification that needs parameters.
    Notification,
    /// A notification that may come without them.
    BareNotification,
}

impl Kind {
    /// Whether the method is a notification, which has no id.
    const fn is_notification(self) -> bool {
        matches!(self, Self::Notification | Self::BareNotification)
    }

    /// Whether the method may come without parameters.
    const fn is_bare(self) -> bool {
        matches!(self, Self::BareCall | Self::BareNotification)
    }
}

/// Every method of `serverMethodInfos`.
const METHODS: [Method; 19] = [
    method("completion/complete", Kind::Call),
    method("server/discover", Kind::BareCall),
    method("initialize", Kind::Call),
    method("ping", Kind::BareCall),
    method("prompts/list", Kind::BareCall),
    method("prompts/get", Kind::Call),
    method("tools/list", Kind::BareCall),
    method("tools/call", Kind::Call),
    method("resources/list", Kind::BareCall),
    method("resources/templates/list", Kind::BareCall),
    method("resources/read", Kind::Call),
    method("logging/setLevel", Kind::Call),
    method("resources/subscribe", Kind::Call),
    method("subscriptions/listen", Kind::Call),
    method("resources/unsubscribe", Kind::Call),
    method("notifications/cancelled", Kind::BareNotification),
    method("notifications/initialized", Kind::BareNotification),
    method("notifications/roots/list_changed", Kind::BareNotification),
    method("notifications/progress", Kind::Notification),
];

/// A [`Method`].
const fn method(name: &'static str, kind: Kind) -> Method {
    Method { name, kind }
}

/// The methods that a session answers before it is initialized.
pub const BEFORE_INITIALIZE: [&str; 6] = [
    "initialize",
    "ping",
    "logging/setLevel",
    "resources/subscribe",
    "resources/unsubscribe",
    "server/discover",
];

/// The methods that the protocol of 2026-07-28 does without.
pub const REMOVED: [&str; 5] = [
    "initialize",
    "ping",
    "logging/setLevel",
    "resources/subscribe",
    "resources/unsubscribe",
];

/// The protocol that a call names in its `_meta` for itself.
const NEWEST: &str = "2026-07-28";

/// The member of `_meta` that names the protocol of a call.
const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
/// The member that names the client.
const META_CLIENT: &str = "io.modelcontextprotocol/clientInfo";
/// The member that holds what the client can do.
const META_CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";

/// The code of a protocol the server does not speak.
const UNSUPPORTED: i64 = -32_022;

/// Whether a call with the parameters `params` speaks the protocol of
/// 2026-07-28, which names itself in `_meta` with the client and its
/// capabilities: the SDK's `validateRequestMeta`.
pub fn newer_protocol(params: &Value<'_>) -> Result<bool, Fault> {
    let meta = params.get("_meta");
    let version = meta
        .and_then(|meta| meta.get(META_VERSION))
        .and_then(Value::as_str);
    let Some(version) = version.filter(|version| *version >= NEWEST) else {
        return Ok(false);
    };
    let member = |name| meta?.get(name);
    let invalid = |text: String| Err((INVALID_PARAMS, text, String::new()));
    if member(META_CLIENT).is_some_and(|client| !matches!(client, Value::Object(_) | Value::Null)) {
        return invalid(format!("invalid _meta field {}", quote(META_CLIENT)));
    }
    if !matches!(member(META_CAPABILITIES), Some(Value::Object(_))) {
        return invalid(format!(
            "missing or invalid _meta field {}",
            quote(META_CAPABILITIES)
        ));
    }
    if version != NEWEST {
        let mut data = "{\"supported\":[".to_owned();
        for (at, known) in std::iter::once(&NEWEST).chain(&VERSIONS).enumerate() {
            if at > 0 {
                data.push(',');
            }
            json::write_str(&mut data, known);
        }
        data.push_str("],\"requested\":");
        json::write_str(&mut data, version);
        data.push('}');
        return Err((UNSUPPORTED, "unsupported protocol version".to_owned(), data));
    }
    Ok(true)
}

/// Why a posted message is refused before it reaches the session.
///
/// The SDK's `checkRequest` refuses an unknown method, an id where there
/// should be none or none where there should be one, and no parameters
/// where they are needed.
///
/// # Errors
///
/// The refusal.
pub fn check(message: &Message<'_>) -> Result<(), String> {
    let (method, has_id, params) = match message {
        Message::Call(call) => (&*call.method, true, call.params),
        Message::Notification(note) => (&*note.method, false, note.params),
        Message::Response(_) => return Ok(()),
    };
    let Some(known) = METHODS.iter().find(|known| known.name == method) else {
        return Err(format!(
            "JSON RPC not handled: {} unsupported",
            quote(method)
        ));
    };
    if known.kind.is_notification() && has_id {
        return Err(format!(
            "invalid request: unexpected id for {}",
            quote(method)
        ));
    }
    if !known.kind.is_notification() && !has_id {
        return Err(format!("invalid request: missing id for {}", quote(method)));
    }
    if !known.kind.is_bare() && params.is_empty() {
        return Err("invalid request: missing required \"params\"".to_owned());
    }
    Ok(())
}
