/// Events emitted by the session for the application.
#[derive(Clone, Debug)]
pub enum Event {
    /// The counterparty answered the logon.
    LoggedOn,
}
