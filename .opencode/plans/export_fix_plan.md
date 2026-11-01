# Plan to fix export

Issues:
1. Forward info pattern matching - in Rust 2024 let chains need parens sometimes? Also the code does `if let Some(forward_info) = &msg.forward_info && let Some(source) = forward_info.source.clone() {` which is a let chain - should be fine in edition 2024. But maybe the td_api types are different? Let us look up how it's structured. Also Message has forward_info: Option<MessageForwardInfo>, MessageForwardInfo has source: Option<ForwardSource> - correct.
2. Photo sizes - `photo.sizes.last().unwrap()` could panic if empty. Better to find the largest or just take last. Also need to handle Option.
3. Download - when calling download_file with synchronous=true, tdlib should wait, but the returned File might need to be checked. Also in practice, after synchronous download completes, local.is_downloading_completed should be true. But sometimes you need to wait/poll or call get_file again. Also the code does `while !f.local.is_downloading_completed {}` but if it's already completed, fine. But the progress bar logic is weird.
4. File paths - when downloading, local.path might be in TDLib's download dir. Moving/renaming - if same filesystem fine, else copy. Also need to ensure the target filename is just the basename.
5. Progress bar - does `pb.inc(page.total_count as u64)` each iteration adding total count each time? That makes no sense. Also initializes with msg_count.total_count. Better to just use a spinner or increment by actual messages processed.
6. Getting message count - search_chat_messages with filter Empty might not return all messages? Or maybe better to just not track total count and use spinner.
7. Directory name with special chars from chat title can break things.
8. The forward source - in our export, ForwardedText stores src as ExportedChatMeta{title: source.sender_name, id: source.chat_id}. That looks right based on ForwardSource.
9. When moving files, if the downloaded file's local.path gives just filename or full path - need to handle correctly.
10. Also in the code, after download they do `let new_path = &format!("{}/{}", media, local_file.local.path);` but local_file.local.path might already be a full path or just filename. They pass it directly as filename component which is bad if it's absolute. Should use basename.
