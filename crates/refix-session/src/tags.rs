use refix_message::Tag;

pub(crate) const BEGIN_STRING: Tag = Tag(8);
pub(crate) const MSG_SEQ_NUM: Tag = Tag(34);
pub(crate) const MSG_TYPE: Tag = Tag(35);
pub(crate) const REF_SEQ_NUM: Tag = Tag(45);
pub(crate) const SENDER_COMP_ID: Tag = Tag(49);
pub(crate) const SENDING_TIME: Tag = Tag(52);
pub(crate) const TARGET_COMP_ID: Tag = Tag(56);
pub(crate) const ENCRYPT_METHOD: Tag = Tag(98);
pub(crate) const HEART_BT_INT: Tag = Tag(108);
pub(crate) const REF_TAG_ID: Tag = Tag(371);
pub(crate) const REF_MSG_TYPE: Tag = Tag(372);
pub(crate) const SESSION_REJECT_REASON: Tag = Tag(373);
