use std::{collections::HashMap, sync::Arc};

use indicatif::ProgressBar;
// i think this util is cooked chat
use td_api::{
    FormattedText, InputAnimation, InputAudio, InputChecklist, InputChecklistTask, InputDocument, InputFile, InputMessageContent, InputPhoto, InputPollOption, InputPollType, InputSticker, InputVideo, InputVideoNote, InputVoiceNote, Message, MessageContent, PollType, TextEntityType
};


/// Unwrap a `Result<T, td_api::error::TdError>` coming from a td_api call.
///
/// On `Ok(v)` this evaluates to `v`. On `Err(e)` it prints a clean, colored
/// error message using the current interpreter's color setting and `return`s
/// from the enclosing function early, keeping the REPL alive instead of
/// panicking.
///
/// Usage: `let chat = tri!(self, client.chats().get_chat(id));`
///
/// An optional trailing expression can be supplied as the value to return on
/// error (defaults to `()`): `tri!(self, expr, -1)`.
#[macro_export]
macro_rules! tri {
    ($self:expr, $e:expr) => {
        match $e {
            Ok(v) => v,
            Err(err) => {
                $crate::error!(
                    $self.conf.lock().settings.color,
                    "telegram error {}: {}",
                    err.code,
                    err.message
                );
                return;
            }
        }
    };
    ($self:expr, $e:expr, $ret:expr) => {
        match $e {
            Ok(v) => v,
            Err(err) => {
                $crate::error!(
                    $self.conf.lock().settings.color,
                    "telegram error {}: {}",
                    err.code,
                    err.message
                );
                return $ret;
            }
        }
    }
}

/// Log a td_api `Result` if it failed, ignoring the success value.
///
/// Useful for "fire and forget" calls (pin, delete, etc.) where we don't need
/// the returned value but still want to surface failures instead of silently
/// discarding them with `let _ = ...`.
#[macro_export]
macro_rules! log_err {
	($self:expr, $e:expr) => {
		if let Err(err) = $e {
			$crate::error!(
				$self.conf.lock().settings.color,
				"telegram error {}: {}",
				err.code,
				err.message
			);
		}
	}
}

#[macro_export]
macro_rules! info {
	($colors:expr, $($arg:tt)*) => {
		if $colors {
			color_print::cprintln!(
				"<cyan>{}</cyan>",
				format!($($arg)*)
			);
		} else {
			println!($($arg)*);
		}
	}
}

#[macro_export]
macro_rules! error {
	($colors:expr, $($arg:tt)*) => {
		if $colors {
			color_print::ceprintln!(
				"<red>{}</red>",
				format!($($arg)*)
			);
		} else {
			eprintln!($($arg)*);
		}
	}
}

#[macro_export]
macro_rules! success {
	($colors:expr, $($arg:tt)*) => {
		if $colors {
			color_print::cprintln!(
				"<green>{}</green>",
				format!($($arg)*)
			);
		} else {
			println!($($arg)*);
		}
	}
}

pub fn shorten(max_len_before_shortening: i32, s: &str) -> String {
    if max_len_before_shortening < 0 {
        return s.to_string();
    }
    let max_len = max_len_before_shortening as usize;
    if s.chars().count() > max_len {
        s.chars().take(max_len).collect::<String>() + "..."
    } else {
        s.to_string()
    }
}

pub fn open_links(content: Box<MessageContent>) {
	match *content {
		MessageContent::MessageText { text, .. } => {
			for ent in text.entities {
				if let TextEntityType::TextUrl { url } = ent.r#type {
					if let Err(e) = open::that_detached(&url) {
						eprintln!("failed to open text url \"{}\": {}", url, e);
					}
				} else if let TextEntityType::Url = ent.r#type {
					let url = &text.text[ent.offset as usize..ent.length as usize];

					if let Err(e) = open::that_detached(&url) {
						eprintln!("failed to open url \"{}\": {}", url, e);
					}
				}
			}
		},
		// TODO: add more
		_ => {}
	}
}

pub fn message_content_to_input_message_content(content: MessageContent) -> Option<InputMessageContent> {
    match content {
        MessageContent::MessageText {
            text,
            link_preview_options,
            ..
        } => Some(InputMessageContent::InputMessageText {
            text,
            link_preview_options,
            clear_draft: false,
        }),
 
        MessageContent::MessageAnimation {
            animation,
            caption,
            show_caption_above_media,
            has_spoiler,
			..
        } => Some(InputMessageContent::InputMessageAnimation {
            animation: InputAnimation {
                animation: InputFile::Id {
                    id: animation.animation.id,
                },
                thumbnail: None,
                added_sticker_file_ids: Vec::new(),
                duration: animation.duration,
                width: animation.width,
                height: animation.height,
            },
            caption: Some(caption),
            show_caption_above_media,
            has_spoiler,
        }),
 
        MessageContent::MessageAudio { audio, caption } => {
            Some(InputMessageContent::InputMessageAudio {
                audio: InputAudio {
                    audio: InputFile::Id { id: audio.audio.id },
                    album_cover_thumbnail: None,
                    duration: audio.duration,
                    title: audio.title,
                    performer: audio.performer,
                },
                caption: Some(caption),
            })
        }
 
        MessageContent::MessageDocument { document, caption } => {
            Some(InputMessageContent::InputMessageDocument {
                document: InputDocument {
                    document: InputFile::Id {
                        id: document.document.id,
                    },
                    thumbnail: None,
                    disable_content_type_detection: false,
                },
                caption: Some(caption),
            })
        }
 
        MessageContent::MessagePaidMedia {
            star_count,
            caption,
            show_caption_above_media,
			..
        } => Some(InputMessageContent::InputMessagePaidMedia {
            star_count,
            // NOTE: `PaidMedia` (received) -> `InputPaidMedia` (to send) isn't a pure
            // field-rename (received paid media wraps a MessageContent variant per item,
            // e.g. Photo/Video, while InputPaidMedia wraps the corresponding InputFile).
            // Fill this in against your InputPaidMedia definition; left empty here since
            // it's not one of the types you provided.
            paid_media: Vec::new(),
            caption: Some(caption),
            show_caption_above_media,
            payload: String::new(),
        }),
 
        MessageContent::MessagePhoto {
            photo,
            caption,
            show_caption_above_media,
            has_spoiler,
            ..
        } => Some(InputMessageContent::InputMessagePhoto {
            photo: InputPhoto {
                photo: InputFile::Id {
                    // Largest available size is last in `sizes`.
                    id: photo.sizes.last()?.photo.id,
                },
                thumbnail: None,
                video: None,
                added_sticker_file_ids: Vec::new(),
                width: photo.sizes.last().map(|s| s.width).unwrap_or_default(),
                height: photo.sizes.last().map(|s| s.height).unwrap_or_default(),
            },
            caption: Some(caption),
            show_caption_above_media,
            self_destruct_type: None,
            has_spoiler,
        }),
 
        MessageContent::MessageSticker { sticker, .. } => {
            Some(InputMessageContent::InputMessageSticker {
                sticker: InputSticker {
                    sticker: InputFile::Id {
                        id: sticker.sticker.id,
                    },
                    thumbnail: None,
                    width: sticker.width,
                    height: sticker.height,
                },
                emoji: sticker.emoji,
            })
        }
 
        MessageContent::MessageVideo {
            video,
            caption,
            show_caption_above_media,
            has_spoiler,
            ..
        } => Some(InputMessageContent::InputMessageVideo {
            video: InputVideo {
                video: InputFile::Id { id: video.video.id },
                thumbnail: None,
                cover: None,
                start_timestamp: 0,
                added_sticker_file_ids: Vec::new(),
                duration: video.duration,
                width: video.width,
                height: video.height,
                supports_streaming: video.supports_streaming,
            },
            caption: Some(caption),
            show_caption_above_media,
            self_destruct_type: None,
            has_spoiler,
        }),
 
        MessageContent::MessageVideoNote { video_note, .. } => {
            Some(InputMessageContent::InputMessageVideoNote {
                video_note: InputVideoNote {
                    video_note: InputFile::Id {
                        id: video_note.video.id,
                    },
                    thumbnail: None,
                    duration: video_note.duration,
                    length: video_note.length,
                },
                self_destruct_type: None,
            })
        }
 
        MessageContent::MessageVoiceNote {
            voice_note,
            caption,
            ..
        } => Some(InputMessageContent::InputMessageVoiceNote {
            voice_note: InputVoiceNote {
                voice_note: InputFile::Id {
                    id: voice_note.voice.id,
                },
                duration: voice_note.duration,
                waveform: voice_note.waveform,
            },
            caption: Some(caption),
            self_destruct_type: None,
        }),
 
        MessageContent::MessageLiveLocation {
            location,
            ..
        } => Some(InputMessageContent::InputMessageLiveLocation {
            location,
        }),

        MessageContent::MessageLocation {
            location,
            ..
        } => Some(InputMessageContent::InputMessageLocation {
            location,
        }),
 
        MessageContent::MessageVenue { venue } => {
            Some(InputMessageContent::InputMessageVenue { venue })
        }
 
        MessageContent::MessageContact { contact } => {
            Some(InputMessageContent::InputMessageContact { contact })
        }
 
        MessageContent::MessageDice { emoji, .. } => {
            Some(InputMessageContent::InputMessageDice {
                emoji,
                clear_draft: false,
            })
        }
 
        MessageContent::MessageGame { game } => Some(InputMessageContent::InputMessageGame {
            bot_user_id: 0,
            game_short_name: game.short_name,
        }),
 
        MessageContent::MessageInvoice {
            ..
        } => None,

        MessageContent::MessagePoll { poll, .. } => Some(InputMessageContent::InputMessagePoll {
            question: poll.question,
            options: poll
                .options
                .into_iter()
                .map(|o| InputPollOption {
                    text: o.text,
                    media: None,
                })
                .collect(),
            description: FormattedText {
                text: String::new(),
                entities: Vec::new(),
            },
            media: None,
            is_anonymous: poll.is_anonymous,
            allows_multiple_answers: poll.allows_multiple_answers,
            allows_revoting: poll.allows_revoting,
            members_only: poll.members_only,
            country_codes: poll.country_codes,
            shuffle_options: false,
            hide_results_until_closes: false,
            r#type: Box::new(if let PollType::Regular = poll.r#type {
				InputPollType::Regular { allow_adding_options: true }
			} else if let PollType::Quiz { correct_option_ids, explanation, .. } = poll.r#type {
				// NOTE: the received `explanation_media` is a `PollMedia`, which does not map
				// cleanly to the `InputPollMedia` expected when sending. Dropping it here.
				InputPollType::Quiz { correct_option_ids, explanation, explanation_media: None }
			} else {
				unreachable!()
			}),
            open_period: poll.open_period,
            close_date: poll.close_date,
            is_closed: poll.is_closed,
        }),
 
        MessageContent::MessageChecklist { list: checklist } => {
            Some(InputMessageContent::InputMessageChecklist {
                checklist: InputChecklist {
                    title: checklist.title,
                    tasks: checklist
                        .tasks
                        .into_iter()
                        .map(|t| InputChecklistTask {
                            id: t.id,
                            text: t.text,
                        })
                        .collect(),
                    others_can_add_tasks: checklist.others_can_add_tasks,
                    others_can_mark_tasks_as_done: checklist.others_can_mark_tasks_as_done,
                },
            })
        }
 
        MessageContent::MessageStory {
            story_poster_chat_id,
            story_id,
            ..
        } => Some(InputMessageContent::InputMessageStory {
            story_poster_chat_id,
            story_id,
        }),
 
        // Every other MessageContent variant (chat events, service messages, payment
        // receipts, poll/gift/premium notifications, etc.) has no sendable
        // InputMessageContent equivalent.
        _ => None,
    }
}

/// returns clean filename if file download succeeded
pub fn download_file(cli: &mut td_api::TdClient, color: bool, id: i32, mp: &indicatif::MultiProgress, file_progresses: Arc<parking_lot::Mutex<HashMap<i32, ProgressBar>>>) -> Option<String> {
	let f = cli
		.files()
		.download_file(id, 32, 0, 0, true);

	if let Err(e) = f {
		error!(color, "util::error: failed to download {}: {}", id, e);

		None
	} else if let Ok(f) = f {
		let pb = mp.add(indicatif::ProgressBar::new(f.expected_size as u64));

		pb.set_style(indicatif::ProgressStyle::default_bar()
			.template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({eta}) {msg}")
			.unwrap()
			.progress_chars("#>-"));

		pb.tick();
		pb.enable_steady_tick(std::time::Duration::from_millis(5));

		file_progresses.lock().insert(f.id, pb);

		let name = cli
			.files()
			.clean_file_name(f.local.path.clone());

		let path = if let Ok(name) = name { 
			if name.text.is_empty() { f.local.path } else { name.text }
		} else {
			f.local.path 
		};


		Some(path)
	} else {
		unreachable!()
	}
}

pub fn download_msg(msg: Message) -> Vec<td_api::File> {
	match msg.content.as_ref() {
		MessageContent::MessageAnimation { animation, .. } => vec![animation.animation.clone()],
		MessageContent::MessageAudio { audio, .. } => vec![audio.audio.clone()],
		MessageContent::MessageDocument { document, .. } => vec![document.document.clone()],
		MessageContent::MessagePhoto { photo, video, .. } => {
			let mut files = Vec::new();

			files.extend(photo.sizes.iter().map(|size| size.photo.clone()));

			if let Some(video) = video {
				files.push(video.video.clone());
			}

			files
		}
		MessageContent::MessageSticker { sticker, .. } => vec![sticker.sticker.clone()],
		MessageContent::MessageVideo { video, .. } => vec![video.video.clone()],
		MessageContent::MessageVideoNote { video_note, .. } => vec![video_note.video.clone()],
		MessageContent::MessageVoiceNote { voice_note, .. } => vec![voice_note.voice.clone()],
		MessageContent::MessageAnimatedEmoji { animated_emoji, .. } => {
			let mut files = Vec::new();

			if let Some(sound) = animated_emoji.sound.clone() {
				files.push(sound);
			}

			files
		}
		MessageContent::MessageGame { game } => game.photo.sizes.iter().map(|size| size.photo.clone()).collect::<Vec<_>>(),
		MessageContent::MessageChatChangePhoto { photo } => photo.sizes.iter().map(|size| size.photo.clone()).collect::<Vec<_>>(),
		MessageContent::MessageSuggestProfilePhoto { photo } => photo.sizes.iter().map(|size| size.photo.clone()).collect::<Vec<_>>(),
		_ => vec![]
	}
}
