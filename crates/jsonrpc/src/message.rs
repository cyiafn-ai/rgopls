//! The three kinds of message.

use std::borrow::Cow;

use crate::id::Id;

/// A JSON-RPC message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message<'a> {
    /// A request that expects a response.
    Call(Call<'a>),
    /// A request that gets no response.
    Notification(Notification<'a>),
    /// The answer to a call.
    Response(Response<'a>),
}

/// A request that expects a response with the same id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call<'a> {
    /// The id the response will carry.
    pub id: Id<'a>,
    /// The method to invoke. It is never empty in a decoded call.
    pub method: Cow<'a, str>,
    /// The parameters as JSON text, or nothing when the message had none
    /// or had `null`.
    pub params: &'a [u8],
}

/// A request that gets no response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification<'a> {
    /// The method to invoke. It is never empty in a decoded notification.
    pub method: Cow<'a, str>,
    /// The parameters as JSON text, or nothing when the message had none
    /// or had `null`.
    pub params: &'a [u8],
}

/// The answer to a call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response<'a> {
    /// The id of the call this answers.
    pub id: Id<'a>,
    /// The result as JSON text, or nothing when the message had none or
    /// had `null`. A decoded response can carry a result and an error;
    /// the error counts.
    pub result: &'a [u8],
    /// Why the call failed, if it did.
    pub error: Option<ResponseError<'a>>,
}

/// Why a call failed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResponseError<'a> {
    /// The kind of failure.
    pub code: i64,
    /// A short description.
    pub message: Cow<'a, str>,
    /// More about the failure as JSON text, or nothing when the error had
    /// none or had `null`.
    pub data: &'a [u8],
}
