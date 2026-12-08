//! The three kinds of message.

use std::borrow::Cow;

use gosyntax::literal::quote;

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

/// A call or a notification, as a handler gets it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request<'a> {
    /// The id to answer with if this is a call. A notification has none
    /// and gets no answer.
    pub id: Option<Id<'a>>,
    /// The method to invoke. It is never empty.
    pub method: Cow<'a, str>,
    /// The parameters as JSON text, or nothing when the message had none
    /// or had `null`.
    pub params: &'a [u8],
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
    pub data: Cow<'a, [u8]>,
}

impl<'a> ResponseError<'a> {
    /// The code of Go's `ErrInvalidRequest`.
    pub const INVALID_REQUEST: i64 = -32600;
    /// The code of Go's `ErrMethodNotFound`.
    pub const METHOD_NOT_FOUND: i64 = -32601;
    /// The code of Go's `ErrInternal`.
    pub const INTERNAL: i64 = -32603;
    /// The code of Go's `ErrParse`.
    pub const PARSE: i64 = -32700;
    /// The code of gopls's `RequestCancelledError`.
    pub const CANCELLED: i64 = -32800;

    /// An error with a code and a message, and no data.
    #[must_use]
    pub fn new<M>(code: i64, message: M) -> Self
    where
        M: Into<Cow<'a, str>>,
    {
        let message = message.into();
        let data = Cow::default();
        Self {
            code,
            message,
            data,
        }
    }

    /// The error Go's `MethodNotFound` answers a call of `method` with.
    #[must_use]
    pub fn method_not_found(method: &str) -> Self {
        let method = quote(method);
        let message = format!("JSON RPC method not found: {method}");
        Self::new(Self::METHOD_NOT_FOUND, message)
    }

    /// The error gopls answers a request with that it does not take in the
    /// state it is in, which is Go's `ErrInvalidRequest` around the reason
    /// `detail`.
    #[must_use]
    pub fn invalid_request(detail: &str) -> Self {
        let message = format!("JSON RPC invalid request: {detail}");
        Self::new(Self::INVALID_REQUEST, message)
    }

    /// The error gopls answers a message with that it cannot read, which
    /// is Go's `ErrParse` around the reason `detail`.
    #[must_use]
    pub fn parse(detail: &str) -> Self {
        Self::new(Self::PARSE, format!("JSON RPC parse error: {detail}"))
    }

    /// The error gopls answers a request with that it cannot make sense
    /// of, which is Go's `ErrInternal` around the reason `detail`.
    #[must_use]
    pub fn internal(detail: &str) -> Self {
        let message = format!("JSON RPC internal error: {detail}");
        Self::new(Self::INTERNAL, message)
    }

    /// The error gopls answers a call with that was cancelled.
    #[must_use]
    pub fn cancelled() -> Self {
        Self::new(Self::CANCELLED, "JSON RPC cancelled")
    }

    /// The same error, borrowing nothing.
    #[must_use]
    pub fn into_owned(self) -> ResponseError<'static> {
        ResponseError {
            code: self.code,
            message: self.message.into_owned().into(),
            data: self.data.into_owned().into(),
        }
    }
}
