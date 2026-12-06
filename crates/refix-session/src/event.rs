use refix_message::RawMessage;

/// Events emitted by the session for the application.
#[derive(Clone, Debug)]
pub enum Event {
    /// The counterparty answered the logon.
    LoggedOn,
    /// The counterparty sent an application message.
    Message(RawMessage),
}
