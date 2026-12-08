//! `gopls/handshake` and `gopls/sessions`: how a gopls that forwards to
//! a daemon introduces itself, and what the daemon knows about its
//! sessions. gopls's `handshaker` in `internal/lsprpc`.
//!
//! A server over the standard streams has one session, and answers
//! both all the same.

use std::io::Write;

use gosyntax::literal::quote;
use json::{Shape, Value};
use jsonrpc::{Mismatch, Place, Reply, ResponseError, is_name};

use super::client::Level;
use super::lifecycle::SESSION;
use super::server::{Peer, Server, State};

/// The fields of gopls's `handshakeRequest`, in the order a log line
/// shows them.
const FIELDS: [&str; 4] = ["debugaddr", "logfile", "serverid", "goplspath"];

/// The labels a log line gives the fields, in the same order.
const LABELS: [&str; 4] = ["debug_address", "logfile", "server", "gopls_path"];

/// The error for a handshake that cannot be read. gopls words this one
/// the other way round from every other parse error.
fn unreadable(detail: &str) -> ResponseError<'static> {
    let message = format!("{detail}: JSON RPC parse error");
    ResponseError::new(ResponseError::PARSE, message)
}

/// What the parameters `params` of a handshake say, field by field in
/// the order of [`FIELDS`]. A field is a string, and `null` leaves it as
/// it is.
fn said(params: &[u8]) -> Result<[String; 4], String> {
    let mut fields = [const { String::new() }; 4];
    let mut wrong = None;
    let shape = json::members(params, |name, text| {
        let Some(at) = FIELDS.iter().position(|field| is_name(&name, field)) else {
            return;
        };
        match json::parse(text) {
            Ok(Value::String(value)) => {
                if let Some(field) = fields.get_mut(at) {
                    *field = value.into_owned();
                }
            }
            Ok(Value::Null) => {}
            _ => {
                let found = text.first().copied().and_then(Shape::starting);
                let place = Place::field("handshakeRequest", "string");
                let mismatch = Mismatch::new(found.unwrap_or(Shape::Null), place, &name);
                wrong = wrong.take().or_else(|| Some(mismatch.to_string()));
            }
        }
    });
    match shape {
        // gopls decodes parameters that are absent or `null` as no text.
        Err(_) | Ok(Shape::Null) => Err("unexpected end of JSON input".into()),
        Ok(Shape::Object) => wrong.map_or(Ok(fields), Err),
        Ok(found @ (Shape::Bool | Shape::Number | Shape::String | Shape::Array)) => {
            let place = Place::value("lsprpc.handshakeRequest");
            Err(Mismatch::new(found, place, "").to_string())
        }
    }
}

/// `gopls/handshake`: the editor's side says where it logs and serves
/// debug pages, and hears which session it is and which program serves
/// it.
pub fn handshake<W: Write>(server: &mut Server<W>, params: &[u8]) -> Reply {
    let fields = said(params).map_err(|detail| unreadable(&detail))?;
    let mut text = format!("Handshake session update\n\tupdate_session={SESSION}");
    for (label, value) in LABELS.iter().zip(&fields) {
        text.push_str("\n\t");
        text.push_str(label);
        text.push('=');
        text.push_str(&quote(value));
    }
    server.link.log(Level::Info, &text);
    let [debug_addr, logfile, _, _] = fields;
    server.peer = Peer {
        logfile,
        debug_addr,
    };
    let mut out =
        format!("{{\"sessionID\":\"{SESSION}\",\"logfile\":\"\",\"debugAddr\":\"\",\"goplsPath\":");
    json::write_str(&mut out, &server.executable);
    out.push('}');
    Ok(out)
}

/// `gopls/sessions`: the sessions of this server, which is the one, with
/// what its handshake said, until it is shut down: then there is none.
/// It returns the result.
pub fn sessions<W: Write>(server: &Server<W>) -> String {
    let mut out = String::from("{\"logfile\":\"\",\"debugAddr\":\"\",\"goplsPath\":");
    json::write_str(&mut out, &server.executable);
    out.push_str(",\"currentClientID\":\"");
    out.push_str(SESSION);
    if server.state == State::ShutDown {
        out.push_str("\",\"clients\":null}");
        return out;
    }
    out.push_str("\",\"clients\":[{\"sessionID\":\"");
    out.push_str(SESSION);
    out.push_str("\",\"logfile\":");
    json::write_str(&mut out, &server.peer.logfile);
    out.push_str(",\"debugAddr\":");
    json::write_str(&mut out, &server.peer.debug_addr);
    out.push_str("}]}");
    out
}
