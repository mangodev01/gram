#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct ExportedChat {
	pub meta: ExportedChatMeta,
	pub messages: Vec<ExportedChatMessage>
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct ExportedChatMeta {
	pub title: String,
	pub id: i64,
}

#[derive(Debug, Clone, PartialEq, clap::ValueEnum)]
pub enum ExportedChatFormat {
	Ron,
	Toml,
	Json
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub enum ExportedChatMessage {
	Text {
		text: ExportedFormattedText
	},
	ForwardedText {
		src: ExportedChatMeta, 
		text: ExportedFormattedText
	},
	Photo {
		path: String,
		is_spoiler: bool
	},
	Sticker {
		path: String,
		is_premium: bool
	},
	Checklist {
		list: ExportedChecklist
	},
	Video {
		path: String,
		is_secret: bool
	}
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct ExportedChecklist {
    pub title: ExportedFormattedText,
    pub tasks: Vec<ExportedChecklistTask>,
    pub others_can_add_tasks: bool,
    pub can_add_tasks: bool,
    pub others_can_mark_tasks_as_done: bool,
    pub can_mark_tasks_as_done: bool,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct ExportedChecklistTask {
    pub id: i32,
    pub text: ExportedFormattedText,
    pub completed_by: Option<ExportedMessageSender>,
    pub completion_date: i32,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub enum ExportedMessageSender {
    User { user_id: i64 },
    Chat { chat_id: i64 },
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct ExportedFormattedText {
	pub text: String,
	pub entities: Vec<ExportedTextEntity>
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct ExportedTextEntity {
	pub kind: ExportedTextEntityType,
	pub offset: i32,
	pub length: i32
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub enum ExportedTextEntityType {
    Mention,
    Hashtag,
    Cashtag,
    BotCommand,
    Url,
    EmailAddress,
    PhoneNumber,
    BankCardNumber,
    TonAddress,
    Bold,
    Italic,
    Underline,
    Strikethrough,
    Spoiler,
    Code,
    Pre,
    PreCode {
        #[serde(default)]
        language: String,
    },
    BlockQuote,
    ExpandableBlockQuote,
    TextUrl {
        #[serde(default)]
        url: String,
    }
    ,
    MentionName {
        #[serde(default)]
        user_id: i64,
    }
    ,
    CustomEmoji {
        #[serde(default, with = "td_api::json::td_i64")]
        custom_emoji_id: i64,
    }
    ,
    #[serde(rename = "textEntityTypeMediaTimestamp")]
    MediaTimestamp {
        #[serde(default)]
        media_timestamp: i32,
    }
    ,
    #[serde(rename = "textEntityTypeDateTime")]
    DateTime {
        #[serde(default)]
        unix_time: i32,
        formatting_type: Option<ExportedDateTimeFormattingType>,
    }
    ,
}

#[derive(Debug, Clone, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum ExportedDateTimeFormattingType {
    Relative,
    Absolute {
        time_precision: ExportedDateTimePartPrecision,
        date_precision: ExportedDateTimePartPrecision,
        #[serde(default)]
        show_day_of_week: bool,
    },
}

#[derive(Debug, Clone, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum ExportedDateTimePartPrecision {
    None,
    Short,
    Long,
}

impl From<td_api::TextEntity> for ExportedTextEntity {
    fn from(value: td_api::TextEntity) -> Self {
		Self {
			kind: ExportedTextEntityType::from(value.r#type),
			offset: value.offset,
			length: value.length,
		}
    }
}

impl From<td_api::DateTimeFormattingType> for ExportedDateTimeFormattingType {
    fn from(value: td_api::DateTimeFormattingType) -> Self {
		match value {
			td_api::DateTimeFormattingType::Relative => ExportedDateTimeFormattingType::Relative,
			td_api::DateTimeFormattingType::Absolute { time_precision, date_precision, show_day_of_week } => ExportedDateTimeFormattingType::Absolute { time_precision: time_precision.into(), date_precision: date_precision.into(), show_day_of_week },
		}
    }
}

impl From<td_api::DateTimePartPrecision> for ExportedDateTimePartPrecision {
    fn from(value: td_api::DateTimePartPrecision) -> Self {
		match value {
			td_api::DateTimePartPrecision::None => ExportedDateTimePartPrecision::None,
			td_api::DateTimePartPrecision::Short => ExportedDateTimePartPrecision::Short,
			td_api::DateTimePartPrecision::Long => ExportedDateTimePartPrecision::Long,
		}
    }
}

impl From<td_api::TextEntityType> for ExportedTextEntityType {
    fn from(value: td_api::TextEntityType) -> Self {
		match value {
			td_api::TextEntityType::Mention => ExportedTextEntityType::Mention,
			td_api::TextEntityType::Hashtag => ExportedTextEntityType::Hashtag,
			td_api::TextEntityType::Cashtag => ExportedTextEntityType::Cashtag,
			td_api::TextEntityType::BotCommand => ExportedTextEntityType::BotCommand,
			td_api::TextEntityType::Url => ExportedTextEntityType::Url,
			td_api::TextEntityType::EmailAddress => ExportedTextEntityType::EmailAddress,
			td_api::TextEntityType::PhoneNumber => ExportedTextEntityType::PhoneNumber,
			td_api::TextEntityType::BankCardNumber => ExportedTextEntityType::BankCardNumber,
			td_api::TextEntityType::TonAddress => ExportedTextEntityType::TonAddress,
			td_api::TextEntityType::Bold => ExportedTextEntityType::Bold,
			td_api::TextEntityType::Italic => ExportedTextEntityType::Italic,
			td_api::TextEntityType::Underline => ExportedTextEntityType::Underline,
			td_api::TextEntityType::Strikethrough => ExportedTextEntityType::Strikethrough,
			td_api::TextEntityType::Spoiler => ExportedTextEntityType::Spoiler,
			td_api::TextEntityType::Code => ExportedTextEntityType::Code,
			td_api::TextEntityType::Pre => ExportedTextEntityType::Pre,
			td_api::TextEntityType::PreCode { language } => ExportedTextEntityType::PreCode { language },
			td_api::TextEntityType::BlockQuote => ExportedTextEntityType::BlockQuote,
			td_api::TextEntityType::ExpandableBlockQuote => ExportedTextEntityType::ExpandableBlockQuote,
			td_api::TextEntityType::TextUrl { url } => ExportedTextEntityType::TextUrl { url },
			td_api::TextEntityType::MentionName { user_id } => ExportedTextEntityType::MentionName { user_id },
			td_api::TextEntityType::CustomEmoji { custom_emoji_id } => ExportedTextEntityType::CustomEmoji { custom_emoji_id },
			td_api::TextEntityType::MediaTimestamp { media_timestamp } => ExportedTextEntityType::MediaTimestamp { media_timestamp },
			td_api::TextEntityType::DateTime { unix_time, formatting_type } => ExportedTextEntityType::DateTime { unix_time, formatting_type: formatting_type.map(|dtft| ExportedDateTimeFormattingType::from(dtft)) },
		}
    }
}

impl From<td_api::FormattedText> for ExportedFormattedText {
    fn from(value: td_api::FormattedText) -> Self {
		Self { text: value.text, entities: value.entities.iter().map(|ent| ExportedTextEntity::from(ent.clone())).collect::<Vec<_>>() }
    }
}


impl From<td_api::MessageSender> for ExportedMessageSender {
    fn from(value: td_api::MessageSender) -> Self {
        match value {
            td_api::MessageSender::User { user_id } => ExportedMessageSender::User { user_id },
            td_api::MessageSender::Chat { chat_id } => ExportedMessageSender::Chat { chat_id },
        }
    }
}

impl From<td_api::ChecklistTask> for ExportedChecklistTask {
    fn from(value: td_api::ChecklistTask) -> Self {
        Self {
            id: value.id,
            text: value.text.into(),
            completed_by: value.completed_by.map(Into::into),
            completion_date: value.completion_date,
        }
    }
}

impl From<td_api::Checklist> for ExportedChecklist {
    fn from(value: td_api::Checklist) -> Self {
        Self {
            title: value.title.into(),
            tasks: value.tasks.into_iter().map(Into::into).collect(),
            others_can_add_tasks: value.others_can_add_tasks,
            can_add_tasks: value.can_add_tasks,
            others_can_mark_tasks_as_done: value.others_can_mark_tasks_as_done,
            can_mark_tasks_as_done: value.can_mark_tasks_as_done,
        }
    }
}
