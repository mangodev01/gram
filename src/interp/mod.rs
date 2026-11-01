mod display;
mod notify;
mod watcher;
mod commands;
mod init;

use clap::{CommandFactory, FromArgMatches as _};
use color_print::cformat;
use indicatif::{ProgressBar, ProgressStyle};
use ron::ser::PrettyConfig;
use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
};

use td_api::*;

use crate::{
    Cli, Command, GramChat, conf::GramConf, export, interp::commands::{AuthCommands as _, ChatCommands as _, LabelCommands as _, SettingCommands}, util
};
use crate::util::{log_err, tri};

use std::path::Path;

pub struct Interpreter {
    pub client: Arc<parking_lot::Mutex<TdClient>>,
    // pub nesting: Nesting,
    pub chat_folders: Arc<parking_lot::Mutex<Vec<ChatFolderInfo>>>,
    pub conf: Arc<parking_lot::Mutex<GramConf>>,
    pub conf_path: PathBuf,
    pub should_exit: bool,
    pub chats_loaded: bool,
    pub shutdown: Arc<AtomicBool>,
	pub me: Option<i64>,
}

// TODO: implement nesting so you can `enter` a group/supergroup to manage it without
// referencing the IDs every time
// would look something like this:
//
// pub enum Nesting {
//  None,
//  Group {
//		group_label: String,
//  },
//  SupergroupChannel {
//		supergroup_label: String,
//		channel: String,
//  },
// }

impl Interpreter {
    pub fn run(&mut self, line: Command) {
        self.try_set_me();

		let msg = |ch,msg| {
			let mut cli = self.client.lock();

			let chat_id = self.resolve_chat(ch);

			cli
				.messages()
				.get_message(chat_id, msg)
		};

		let mut last_download_path = String::new();

		let mut download_message_full = |mut cli: parking_lot::MutexGuard<td_api::TdClient>, msg| {
			let files = util::download_msg(msg);

			for file in files {
				let f = cli
					.files()
					.download_file(file.id, 32, 0, 0, true);

				if let Err(e) = f {
					util::error!(self.conf.lock().settings.color, "util::error: failed to download {}: {}", file.remote.id, e);
					continue;
				} else if let Ok(f) = f {
					let pb = indicatif::ProgressBar::new(f.expected_size as u64);

					pb.set_style(ProgressStyle::default_bar()
						.template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({eta}) {msg}")
						.unwrap()
						.progress_chars("#>-"));

					pb.tick();
					pb.enable_steady_tick(std::time::Duration::from_millis(5));

					while !f.local.is_downloading_completed {
						pb.set_position(f.local.downloaded_size as u64);
					}

					pb.finish_with_message("done");

					let name = cli
						.files()
						.clean_file_name(f.local.path.clone());

					let path = if let Ok(name) = name { 
						if name.text.is_empty() { f.local.path } else { name.text }
					} else {
						f.local.path 
					};

					util::success!(self.conf.lock().settings.color, "util::success: downloaded {}", path);

					last_download_path = path.clone();
				}
			}
		};

        match line {
            Command::Login => self.auth(),
            Command::Logout => self.unauth(),
            Command::Version => println!("gram v0.0.1"),
            Command::Exit => self.should_exit = true,
            Command::Chats { limit, chat_list } => self.chats(limit, chat_list),
            Command::Folders => self.folders(),
            Command::Read { target_chat, limit } => self.read(target_chat, limit),
            Command::Settings { key, value } => self.settings(key, value),
            Command::Send {
                target_chat,
                message,
            } => {
                let joined = message.join(" ");

                match crate::message_content(&joined) {
                    Ok(content) => self.send(target_chat, None, content),
                    Err(e) => util::error!(self.conf.lock().settings.color, "util::error: {}", e),
                }
            },
			Command::Compose { target_chat } => {
				let msg = match edit::edit("") {
					Err(e) => {
						util::error!(self.conf.lock().settings.color, "util::error: {}", e);
						return;
					},
					Ok(msg) => msg
				};

                match crate::message_content(&msg) {
                    Ok(content) => self.send(target_chat, None, content),
                    Err(e) => util::error!(self.conf.lock().settings.color, "util::error: {}", e),
                }
			},
			Command::Download { target_chat, message } => {
				let mut cli = self.client.lock();
				let uid = self.resolve_chat(target_chat);

				let msg = tri!(self, cli
					.messages()
					.get_message(uid, message));

				download_message_full(cli, msg);
			},
			Command::Open { target_chat, message } => {
				let mut cli = self.client.lock();
				let uid = self.resolve_chat(target_chat);

				let msg = tri!(self, cli
					.messages()
					.get_message(uid, message));

				download_message_full(cli, msg.clone());

				if let Err(e) = open::that_detached(&last_download_path) {
					util::error!(self.conf.lock().settings.color, "failed to open file {}: {}", last_download_path, e);
				}

				util::open_links(msg.content);
			},
			Command::Toml {
				target_chat,
				target_message,
			} => {
				let msg = tri!(self, msg(target_chat, target_message));

				let toml = toml::to_string_pretty(&msg).unwrap();
				let color = self.conf.lock().settings.color;

				util::success!(color, "{}", toml);
			},
			Command::Ron {
				target_chat,
				target_message,
			} => {
				fn rename_type(value: &mut serde_json::Value) {
					match value {
						serde_json::Value::Object(obj) => {
							if let Some(value) = obj.remove("@type") {
								obj.insert("_type".into(), value);
							}

							for value in obj.values_mut() {
								rename_type(value);
							}
						}
						serde_json::Value::Array(arr) => {
							for value in arr {
								rename_type(value);
							}
						}
						_ => {}
					}
				}

				let msg = tri!(self, msg(target_chat, target_message));

				let mut val = serde_json::to_value(&msg).unwrap();
				rename_type(&mut val);
				
				let ron = ron::ser::to_string_pretty(&val, PrettyConfig::default()).unwrap();
				let color = self.conf.lock().settings.color;

				util::success!(color, "{}", ron);
			},
			Command::Json {
				target_chat,
				target_message,
			} => {
				let msg = tri!(self, msg(target_chat, target_message));

				let json = serde_json::to_string_pretty(&msg).unwrap();
				let color = self.conf.lock().settings.color;

				util::success!(color, "{}", json);
			},
			Command::Forward {
				target_chat,
				target_message,
				to,
			} => {
				self.forward(target_chat, target_message, to, true);
			},
			Command::Repost {
				target_chat,
				target_message,
				to,
			} => {
				self.forward(target_chat, target_message, to, false);
			},
			Command::Text { 
				target_chat,
				message
			} => {
				let joined = message.join(" ");

				self.send(target_chat, None, crate::text_content(&joined));
			}
			Command::Pin { target_chat, target_message } => {
				let mut cli = self.client.lock();

				let chat_id = self.resolve_chat(target_chat);

				log_err!(self, cli.messages().pin_chat_message(chat_id, target_message, true, false));
			},
			Command::Unpin { target_chat, target_message } => {
				let mut cli = self.client.lock();

				let chat_id = self.resolve_chat(target_chat);

				log_err!(self, cli.messages().unpin_chat_message(chat_id, target_message));
			},
			Command::Search { q } => {
				let (target_chat, q) = if q.first().map(String::as_str) == Some("in") {
					let chat = q.get(1).cloned().unwrap_or_default();
					let target_chat = Some(match chat.parse::<i64>() {
						Ok(id) => GramChat::ChatId(id),
						Err(_) => GramChat::Label(chat),
					});
					let rest = q.get(2..).unwrap_or(&[]).join(" ");
					(target_chat, rest)
				} else {
					(None, q.join(" "))
				};

				self.search_messages(target_chat, q);
			},
			Command::Gsearch { q } => {
				self.search_messages(None, q.join(""));
			},
			Command::Doc { 
				target_chat,
				message
			} => {
				let joined = message.join(" ");

				let doc_path = Path::new(&joined);

				if !doc_path.exists() {
					util::error!(self.conf.lock().settings.color,
						"document at path {} does not exist.",
						doc_path.to_string_lossy().to_string());

					return;
				}

				self.send(target_chat, None, crate::doc_content(doc_path));
			}
			Command::Me => {
				let mut cli = self.client.lock();

				let me = tri!(self, cli.general().get_me());

				let me_full = tri!(self, cli.users().get_user_full_info(me.id));

				self.print_user_full(me, me_full);
			}
            Command::Note { chat, note } => {
                let mut cli = self.client.lock();

                let chat_id = self.resolve_chat(chat);

                tri!(
                    self,

                    cli
                        .users()
                        .set_user_note(chat_id, FormattedText { text: note, entities: vec![] })
                );
            }
			Command::Chat { chat } => {
				if !self.ensure_chats_loaded() {
					return;
				}

				let mut cli = self.client.lock();
				let chat_id = self.resolve_chat(chat);

				let user = tri!(self, cli.chats().get_chat(chat_id));

				match user.r#type {
					ChatType::Private { user_id } => {
						let user = tri!(self, cli.users().get_user(user_id));

						let user_full = tri!(self, cli.users().get_user_full_info(user_id));

						self.print_user_full(user, user_full);
					},
					ChatType::BasicGroup { basic_group_id } => {
						let basic_group = tri!(self, cli.groups().get_basic_group_full_info(basic_group_id));

						let basic_group_partial_info = tri!(self, cli.groups().get_basic_group(basic_group_id));

						self.print_basic_group_meta(basic_group_partial_info, basic_group.clone());

						for member in basic_group.members {
							if let MessageSender::User { user_id } = member.member_id {
								let user = tri!(self, cli.users().get_user(user_id));

								let user_full = tri!(self, cli.users().get_user_full_info(user_id));

								self.print_user_full(user, user_full);
							}
						}
					},
					ChatType::Supergroup { supergroup_id, .. } => {
                        let super_group_full_info = tri!(self, cli.groups().get_supergroup_full_info(supergroup_id));

                        let super_group = tri!(self, cli.groups().get_supergroup(supergroup_id));

                        let members = tri!(self, cli.groups().get_supergroup_members(supergroup_id, None, 0, 10000));

                        self.print_super_group_meta(super_group, super_group_full_info.clone());

						for member in members.members {
							if let MessageSender::User { user_id } = member.member_id {
								let user = tri!(self, cli.users().get_user(user_id));

								let user_full = tri!(self, cli.users().get_user_full_info(user_id));

								self.print_user_full(user, user_full);
							}
						}
                    },
					ChatType::Secret { secret_chat_id, user_id } => {
                        let user = tri!(self, cli.users().get_user(user_id));

                        let user_full = tri!(self, cli.users().get_user_full_info(user_id));

                        let chat = tri!(self, cli.chats().get_secret_chat(secret_chat_id));

                        util::info!(self.conf.lock().settings.color, "secret chat layer: {}", chat.layer);

                        self.print_user_full(user, user_full);
                    },
				}
			}
			Command::Export { target_chat, format } => {
				let mut cli = self.client.lock();

				let chat = self.resolve_chat(target_chat);

				let mut from_id = 0;

				let mut exported_messages = vec![];

				let chat_info = tri!(self, cli
					.chats()
					.get_chat(chat));

				let meta = export::ExportedChatMeta {
					title: chat_info.title.clone(),
					id: chat_info.id,
				};

				let date = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
				let color = self.conf.lock().settings.color;

				let safe_title: String = meta.title.chars().map(|c| if c.is_alphanumeric() || c==' ' || c=='-' || c=='_' { c } else { '_' }).collect();
				let chat_export_dir = format!("{}-{}", safe_title.trim(), date);
				let media = format!("{}/media", chat_export_dir);
				let _ = std::fs::create_dir_all(&media);

				let pb = ProgressBar::new_spinner();
				pb.set_style(ProgressStyle::default_spinner()
					.template("{spinner:.green} [{elapsed_precise}] {msg}")
					.unwrap());
				pb.enable_steady_tick(std::time::Duration::from_millis(50));
				pb.set_message("exporting...");

				loop {
					let page = tri!(self, cli
						.chats()
						.get_chat_history(chat, from_id, 0, 100, false));

					let Some(msgs) = page.messages else {
						break;
					};

					if msgs.is_empty() {
						break;
					}

					let exported_page: Vec<_> = msgs.iter().flat_map(|msg| {
						match &*msg.content {
							MessageContent::MessageText { text, .. } => {
								if let Some(forward_info) = &msg.forward_info {
									if let Some(source) = forward_info.source.clone() {
										let src = export::ExportedChatMeta {
											title: source.sender_name.clone(),
											id: source.chat_id,
										};
										return Some(export::ExportedChatMessage::ForwardedText { src, text: text.clone().into() });
									}
								}
								Some(export::ExportedChatMessage::Text { text: text.clone().into() })
							},
							MessageContent::MessagePhoto { photo, has_spoiler, .. } => {
								let photo_size = match photo.sizes.last() {
									Some(p) => p,
									None => return None,
								};
								let mut local_file = match cli
									.files()
									.download_file(photo_size.photo.id, 32, 0, 0, true) {
									Ok(f) => f,
									Err(e) => {
										util::error!(color, "download failed: {e:?}");
										return None;
									}
								};
								if !local_file.local.is_downloading_completed {
									for _ in 0..300 {
										std::thread::sleep(std::time::Duration::from_millis(100));
										if let Ok(f) = cli.files().get_file(local_file.id) {
											local_file = f;
											if local_file.local.is_downloading_completed { break; }
										} else { break; }
									}
								}
								let orig_path = std::path::Path::new(&local_file.local.path);
								let fname = match orig_path.file_name() {
									Some(n) => n.to_string_lossy().to_string(),
									None => return None,
								};
								let new_path = format!("{}/{}", media, fname);
								if orig_path.exists() {
									let _ = std::fs::rename(orig_path, &new_path);
									if !std::path::Path::new(&new_path).exists() {
										let _ = std::fs::copy(orig_path, &new_path);
									}
								}
								Some(export::ExportedChatMessage::Photo { path: new_path, is_spoiler: *has_spoiler })
							},
							MessageContent::MessageSticker { sticker, is_premium } => {
								let mut local_file = match cli
									.files()
									.download_file(sticker.sticker.id, 32, 0, 0, true) {
									Ok(f) => f,
									Err(e) => {
										util::error!(color, "download failed: {e:?}");
										return None;
									}
								};
								if !local_file.local.is_downloading_completed {
									for _ in 0..300 {
										std::thread::sleep(std::time::Duration::from_millis(100));
										if let Ok(f) = cli.files().get_file(local_file.id) {
											local_file = f;
											if local_file.local.is_downloading_completed { break; }
										} else { break; }
									}
								}
								let orig_path = std::path::Path::new(&local_file.local.path);
								let fname = match orig_path.file_name() {
									Some(n) => n.to_string_lossy().to_string(),
									None => return None,
								};
								let new_path = format!("{}/{}", media, fname);
								if orig_path.exists() {
									let _ = std::fs::rename(orig_path, &new_path);
									if !std::path::Path::new(&new_path).exists() {
										let _ = std::fs::copy(orig_path, &new_path);
									}
								}
								Some(export::ExportedChatMessage::Sticker { path: new_path, is_premium: *is_premium })
							},
							MessageContent::MessageChecklist { list } => {
								Some(export::ExportedChatMessage::Checklist { list: list.clone().into() })
							},
							MessageContent::MessageVideo { video, is_secret, .. } => {
								let mut local_file = match cli
									.files()
									.download_file(video.video.id, 32, 0, 0, true) {
									Ok(f) => f,
									Err(e) => {
										util::error!(color, "download failed: {e:?}");
										return None;
									}
								};
								if !local_file.local.is_downloading_completed {
									for _ in 0..300 {
										std::thread::sleep(std::time::Duration::from_millis(100));
										if let Ok(f) = cli.files().get_file(local_file.id) {
											local_file = f;
											if local_file.local.is_downloading_completed { break; }
										} else { break; }
									}
								}
								let orig_path = std::path::Path::new(&local_file.local.path);
								let fname = match orig_path.file_name() {
									Some(n) => n.to_string_lossy().to_string(),
									None => return None,
								};
								let new_path = format!("{}/{}", media, fname);
								if orig_path.exists() {
									let _ = std::fs::rename(orig_path, &new_path);
									if !std::path::Path::new(&new_path).exists() {
										let _ = std::fs::copy(orig_path, &new_path);
									}
								}
								Some(export::ExportedChatMessage::Video { path: new_path, is_secret: *is_secret })
							},
							_ => None
						}
					}).collect::<Vec<_>>();

					pb.inc(msgs.len() as u64);

					if let Some(last) = msgs.last() {
						from_id = last.id;
					} else {
						break;
					}
					exported_messages.extend(exported_page);
				}

				pb.finish_and_clear();

				let chat_export = export::ExportedChat {
					meta,
					messages: exported_messages,
				};

				let (file, contents) = match format {
					export::ExportedChatFormat::Ron => {
						let ron = ron::ser::to_string_pretty(&chat_export, PrettyConfig::default()).unwrap();
						("chat.ron", ron)
					},
					export::ExportedChatFormat::Toml => {
						let toml = toml::ser::to_string_pretty(&chat_export).unwrap();
						("chat.toml", toml)
					},
					export::ExportedChatFormat::Json => {
						let json = serde_json::ser::to_string_pretty(&chat_export).unwrap();
						("chat.json", json)
					},
				};

				std::fs::write(format!("{}/{}", chat_export_dir, file), contents).unwrap();

				util::success!(color, "saved chat history to: {}/{}", chat_export_dir, file);
			}
			Command::Delete { 
				target_chat,
				target_message,
			} => {
				let chat = self.resolve_chat(target_chat);

				log_err!(self, self.client.lock().messages().delete_messages(chat, vec![target_message], true));
			}
			Command::Edit { 
				target_chat,
				target_message,
				message,
			} => {
				let chat = self.resolve_chat(target_chat);

				log_err!(self, self.client.lock().messages().edit_message_text(chat, target_message, None, InputMessageContent::InputMessageText {
					text: FormattedText {
						text: message.join(" ").to_owned(),
						entities: vec![],
					},
					link_preview_options: None,
					clear_draft: false
				}));
			}
            Command::Reply {
                target_chat,
                target_message,
                message,
            } => {
                let joined = message.join(" ");
                match crate::message_content(&joined) {
                    Ok(content) => self.send(target_chat, target_message, content),
                    Err(e) => util::error!(self.conf.lock().settings.color, "util::error: {}", e),
                }
            }
            Command::Label { chat_id, label } => {
                if label.is_none() {
                    self.get_label(chat_id);
                } else if let Some(label) = label {
                    self.label(chat_id, label);
                }
            }
			Command::Script(files) => {
				for file in &files {
					if !Path::new(&file).exists() {
						util::error!(
							self.conf.lock().settings.color,
							"script file {} doesnt exist", file.clone()
						);

						return;
					}
				}

                util::info!(self.conf.lock().settings.color, "are you sure you wanna run the following scripts: \n\t{}? [Y/n]", files.join(","));

                let mut buf = String::new();

                if let Err(e) = std::io::stdin().read_line(&mut buf) {
                    util::error!(self.conf.lock().settings.color, "failed to read from stdin: {}", e);
                    return
                }

                let buf = buf.trim().to_lowercase();

                if buf != "y" && buf != "yes" && buf != "yea" && buf != "" {
                    util::info!(self.conf.lock().settings.color, "cancelling operation.");
                    return
                }

				for file in files {
					let contents = std::fs::read_to_string(&file).unwrap();
					let lines = contents.lines();

					for (i, line) in lines.enumerate() {
						let args = std::iter::once("gram").chain(line.split_whitespace());

						let matches = Cli::command().try_get_matches_from(args);

						if let Ok(matches) = matches {
							let cli = Cli::from_arg_matches(&matches);

							if let Ok(cli) = cli {
								self.run(cli.subcommand);
							} else if let Err(e) = cli {
								util::error!(
									self.conf.lock().settings.color,
									"command conversion error in {}:{} -> {}",
									file,
									i+1,
									e
								);
							}
						} else if let Err(e) = matches {
							util::error!(
								self.conf.lock().settings.color,
								"parse error in {}:{} -> {}",
								file,
								i+1,
								e
							);
						}
					}
				}
			},
            _ => {}
        }
    }

    fn try_set_me(&mut self) {
        if self.me.is_some() {
            return;
        }

        let mut client = self.client.lock();

        if matches!(client.state(), AuthorizationState::Ready) {
            if let Ok(me) = client.general().get_me() {
                self.me = Some(me.id);
            }
        }
    }

    pub fn prompt(&self) -> String {
        if self.conf.lock().settings.color {
            cformat!("<m!,bold>gram></>")
        } else {
            "gram>".to_string()
        }
    }
}
