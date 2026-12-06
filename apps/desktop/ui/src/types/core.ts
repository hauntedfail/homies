// Exact TypeScript wire contract matching homies-core, homies-tdlib, homies-hermes, and homies-security.

export type AuthorizationState =
  | { state: "wait_tdlib_parameters" }
  | { state: "wait_phone_number" }
  | { state: "wait_other_device_confirmation"; link: string }
  | { state: "wait_code" }
  | { state: "wait_password"; password_hint: string; has_recovery_email_address: boolean }
  | { state: "ready" }
  | { state: "logging_out" }
  | { state: "closing" }
  | { state: "closed" };

export type ConnectionState =
  | "waiting_for_network"
  | "connecting_to_proxy"
  | "connecting"
  | "updating"
  | "ready";

export type ChatType =
  | { kind: "private"; user_id: number }
  | { kind: "basic_group"; basic_group_id: number }
  | { kind: "supergroup"; supergroup_id: number; is_channel: boolean; is_forum: boolean }
  | { kind: "secret"; secret_chat_id: number; user_id: number };

export type ChatList =
  | { kind: "main" }
  | { kind: "archive" }
  | { kind: "folder"; folder_id: number };

export interface ChatFolderInfo {
  id: number;
  name: string;
  icon_name: string | null;
  color_id: number;
}

export interface ChatPosition {
  list: ChatList;
  order: number;
  is_pinned: boolean;
}

export type TextEntityType =
  | { kind: "bold" }
  | { kind: "italic" }
  | { kind: "underline" }
  | { kind: "strikethrough" }
  | { kind: "spoiler" }
  | { kind: "code" }
  | { kind: "pre"; language: string }
  | { kind: "pre_code"; language: string }
  | { kind: "block_quote" }
  | { kind: "expandable_block_quote" }
  | { kind: "text_url"; url: string }
  | { kind: "mention" }
  | { kind: "hashtag" }
  | { kind: "bot_command" }
  | { kind: "custom_emoji"; custom_emoji_id: number };

export interface TextEntity {
  offset: number;
  length: number;
  entity_type: TextEntityType;
}

export interface FormattedText {
  text: string;
  entities: TextEntity[];
}

export type InlineKeyboardButton =
  | { kind: "callback"; text: string; data: string }
  | { kind: "url"; text: string; url: string }
  | { kind: "switch_inline"; text: string; query: string };

export type ReplyMarkup =
  | { kind: "inline_keyboard"; rows: InlineKeyboardButton[][] }
  | { kind: "remove_keyboard"; is_personal: boolean }
  | { kind: "force_reply"; input_field_placeholder: string };

export type RichMessageBlock =
  | { kind: "paragraph"; text: string }
  | { kind: "heading"; level: number; text: string }
  | { kind: "preformatted"; text: string; language: string }
  | { kind: "block_quote"; text: string; caption: string }
  | { kind: "divider" }
  | { kind: "raw"; block_type: string; raw: unknown };

export interface PollOption {
  text: string;
  voter_count: number;
  vote_percentage: number;
  is_chosen: boolean;
}

export interface PollData {
  id: number;
  question: string;
  options: PollOption[];
  total_voter_count: number;
  is_anonymous: boolean;
  is_closed: boolean;
  allow_multiple_answers: boolean;
  is_quiz: boolean;
}

export interface MessageReaction {
  emoji: string;
  total_count: number;
  is_chosen: boolean;
}

export type MessageSender =
  | { kind: "user"; user_id: number }
  | { kind: "chat"; chat_id: number };

export type MessageContent =
  | { kind: "text"; text: FormattedText }
  | { kind: "photo"; file_id: number; caption: FormattedText; has_spoiler: boolean }
  | { kind: "video"; file_id: number; duration: number; caption: FormattedText; has_spoiler: boolean }
  | { kind: "animation"; file_id: number; duration: number; caption: FormattedText }
  | { kind: "voice_note"; file_id: number; duration: number; waveform: string; caption: FormattedText }
  | { kind: "audio"; file_id: number; duration: number; title: string; performer: string; caption: FormattedText }
  | { kind: "document"; file_id: number; file_name: string; mime_type: string; caption: FormattedText }
  | { kind: "sticker"; file_id: number; emoji: string; width: number; height: number }
  | { kind: "poll"; poll: PollData }
  | { kind: "location"; latitude: number; longitude: number }
  | { kind: "rich_message"; blocks: RichMessageBlock[]; is_rtl: boolean; is_full: boolean }
  | { kind: "chat_change_title"; title: string }
  | { kind: "forum_topic_created"; name: string }
  | { kind: "forum_topic_edited"; name: string }
  | { kind: "screenshot_taken" }
  | { kind: "chat_set_message_auto_delete_time"; message_auto_delete_time: number }
  | { kind: "unsupported" };

export interface Message {
  id: number;
  chat_id: number;
  message_thread_id: number;
  sender: MessageSender | null;
  is_outgoing: boolean;
  date: number;
  edit_date: number;
  reply_to_message_id: number | null;
  content: MessageContent;
  reply_markup: ReplyMarkup | null;
  reactions: MessageReaction[];
}

export type SecretChatState = "pending" | "ready" | "closed";

export interface SecretChat {
  id: number;
  user_id: number;
  state: SecretChatState;
  is_outbound: boolean;
  key_hash: string;
  layer: number;
}

export interface SecretChatFingerprint {
  hex_grouped: string;
  grid_4x4: number[][];
  key_byte_len: number;
  single_device_notice: string;
}

export interface SponsoredMessage {
  message_id: number;
  is_recommended: boolean;
  can_be_reported: boolean;
  content: MessageContent;
  sponsor_title: string;
  sponsor_url: string | null;
  additional_info: string | null;
}

export interface SponsoredMessageView {
  chat_id: number;
  message: SponsoredMessage;
  viewed: boolean;
}

export interface TopicView {
  chat_id: number;
  message_thread_id: number;
  name: string;
  icon_custom_emoji_id?: number | null;
  is_general: boolean;
  is_closed: boolean;
  is_pinned: boolean;
  is_hidden: boolean;
  is_deleted: boolean;
}

export interface DraftStreamView {
  chat_id: number;
  forum_topic_id: number;
  draft_id: number;
  raw_text: string;
  thinking_text: string;
  visible_text: string;
  thinking_open: boolean;
  rich_blocks: RichMessageBlock[];
  revision: number;
}

export interface AccountView {
  id: string;
  display_name: string;
  phone_hint?: string | null;
  auth_state: AuthorizationState;
  connection_state: ConnectionState;
  is_active: boolean;
}

export interface ChatSummary {
  id: number;
  chat_type: ChatType;
  title: string;
  unread_count: number;
  last_message_preview?: string | null;
  last_message_date?: number | null;
  is_pinned: boolean;
  is_archived: boolean;
  mute_for: number;
  message_auto_delete_time: number;
  view_as_topics: boolean;
  is_secret: boolean;
  secret_chat_id?: number | null;
  positions: ChatPosition[];
  draft_text?: string | null;
}

export type ProxyKind =
  | { type: "socks5"; username: string | null; password: string | null }
  | { type: "http"; username: string | null; password: string | null; http_only: boolean }
  | { type: "mt_proto"; secret: string };

export interface ProxyConfig {
  server: string;
  port: number;
  kind: ProxyKind;
  enabled: boolean;
}

export interface AgentEndpoint {
  id: string;
  display_name: string;
  base_http_url: string;
  profile?: string | null;
  enabled: boolean;
  role_tag?: string | null;
}

export type ServerPromptKind =
  | "approval"
  | "clarify"
  | "sudo"
  | "secret"
  | { other: string };

export interface ServerPromptRequest {
  id: string;
  kind: ServerPromptKind;
  prompt: string;
  options: string[];
  metadata: Record<string, unknown>;
}

export interface ProfileInfo {
  name: string;
  display_name?: string | null;
  active: boolean;
  model?: string | null;
}

export interface SubagentInfo {
  id: string;
  role?: string | null;
  status?: string | null;
  session_id?: string | null;
  model?: string | null;
}

export interface AgentToolEventView {
  call_id: string;
  name: string;
  arguments: unknown;
  output?: unknown;
  is_error: boolean;
  completed: boolean;
}

export interface AgentSessionView {
  agent_id: string;
  display_name: string;
  base_http_url: string;
  profile?: string | null;
  role_tag?: string | null;
  enabled: boolean;
  connected: boolean;
  session_id?: string | null;
  server_version?: string | null;
  active_run_id?: string | null;
  run_status?: string | null;
  streaming_thinking: string;
  streaming_text: string;
  tool_events: AgentToolEventView[];
  pending_prompts: ServerPromptRequest[];
  profiles: ProfileInfo[];
  subagents: SubagentInfo[];
  last_error?: string | null;
}

export interface MediaFileView {
  file_id: number;
  local_path?: string | null;
  vault_media_id?: string | null;
  mime_type?: string | null;
  size: number;
  downloaded_size: number;
  is_downloading_active: boolean;
  is_downloading_completed: boolean;
}

export interface DualPlaneHealth {
  telegram_connected: boolean;
  telegram_state: ConnectionState;
  telegram_last_error?: string | null;
  hermes_connected_agents: number;
  hermes_total_agents: number;
  hermes_last_error?: string | null;
  kill_switch_enabled: boolean;
  proxy_active: boolean;
}

export interface AppStateSnapshot {
  locked: boolean;
  active_account_id?: string | null;
  accounts: AccountView[];
  selected_chat_list: ChatList;
  folders: ChatFolderInfo[];
  chats: ChatSummary[];
  open_chat_id?: number | null;
  open_chat_messages: Message[];
  open_chat_has_more: boolean;
  open_chat_oldest_message_id?: number | null;
  secret_chats: SecretChat[];
  secret_fingerprints: Record<string, SecretChatFingerprint>;
  topics: Record<string, TopicView[]>;
  degraded_bot_chats: number[];
  sponsored_messages: Record<string, SponsoredMessageView[]>;
  draft_streams: DraftStreamView[];
  media_files?: Record<string, MediaFileView>;
  agents: AgentSessionView[];
  health: DualPlaneHealth;
  salvaged_from_corruption: boolean;
}

export type CoreCommand =
  | { command: "add_account"; account_id?: string; display_name: string; phone_hint?: string }
  | { command: "switch_account"; account_id: string }
  | { command: "request_qr_login"; other_user_ids?: number[] }
  | { command: "set_auth_phone"; phone_number: string }
  | { command: "submit_auth_code"; code: string }
  | { command: "submit_auth_password"; password: string }
  | { command: "logout" }
  | { command: "set_passcode"; passcode: string }
  | { command: "lock_app" }
  | { command: "unlock_with_passcode"; passcode: string }
  | { command: "add_proxy"; proxy: ProxyConfig }
  | { command: "set_kill_switch"; enabled: boolean }
  | { command: "configure_privacy"; config: Record<string, unknown> }
  | { command: "load_chats"; chat_list: ChatList; limit: number }
  | { command: "open_chat"; chat_id: number }
  | { command: "load_more_history"; chat_id: number; from_message_id?: number; limit: number }
  | { command: "select_folder"; chat_list: ChatList }
  | { command: "toggle_pin_chat"; chat_list: ChatList; chat_id: number; is_pinned: boolean }
  | { command: "toggle_archive_chat"; chat_id: number; archive: boolean }
  | { command: "set_chat_mute"; chat_id: number; mute_for: number; use_default_mute_for?: boolean }
  | { command: "set_chat_draft"; chat_id: number; message_thread_id?: number; text?: string | null; reply_to_message_id?: number | null }
  | { command: "create_secret_chat"; user_id: number }
  | { command: "close_secret_chat"; secret_chat_id: number; chat_id?: number }
  | { command: "set_chat_auto_delete_time"; chat_id: number; ttl: number }
  | { command: "inspect_secret_chat_fingerprint"; secret_chat_id: number }
  | { command: "ingest_secret_media"; chat_id: number; media_id: string; mime_type: string; plaintext_path: string; td_file_id?: number }
  | { command: "load_forum_topics"; chat_id: number; query?: string; limit: number }
  | { command: "create_forum_topic"; chat_id: number; name: string; icon_custom_emoji_id?: number }
  | { command: "edit_forum_topic"; chat_id: number; message_thread_id: number; name: string; edit_icon_custom_emoji?: boolean; icon_custom_emoji_id?: number }
  | { command: "toggle_topic_closed"; chat_id: number; message_thread_id: number; is_closed: boolean }
  | { command: "delete_forum_topic"; chat_id: number; message_thread_id: number }
  | { command: "load_sponsored_messages"; chat_id: number }
  | { command: "view_sponsored_message"; chat_id: number; message_id: number; is_media_click?: boolean; from_fullscreen?: boolean }
  | { command: "send_text"; chat_id: number; text: string; entities?: TextEntity[]; reply_to_message_id?: number | null; quote_text?: FormattedText | null; message_thread_id?: number; schedule_date?: number | null; disable_notification?: boolean }
  | { command: "edit_message"; chat_id: number; message_id: number; text: string; entities?: TextEntity[] }
  | { command: "delete_messages"; chat_id: number; message_ids: number[]; revoke?: boolean }
  | { command: "forward_messages"; chat_id: number; from_chat_id: number; message_ids: number[]; send_copy?: boolean; remove_caption?: boolean }
  | { command: "pin_message"; chat_id: number; message_id: number; pin: boolean; disable_notification?: boolean; only_for_self?: boolean }
  | { command: "toggle_reaction"; chat_id: number; message_id: number; emoji: string; add: boolean; is_big?: boolean }
  | { command: "vote_poll"; chat_id: number; message_id: number; option_ids: number[] }
  | { command: "click_inline_button"; chat_id: number; message_id: number; payload_base64: string }
  | { command: "search_chats"; query: string; limit: number }
  | { command: "search_messages"; chat_id: number; query: string; from_message_id?: number; offset?: number; limit: number; message_thread_id?: number }
  | { command: "download_media"; chat_id: number; file_id: number; mime_type?: string | null }
  | { command: "cancel_media_download"; file_id: number }
  | { command: "send_media"; chat_id: number; kind: "photo" | "video" | "document"; local_path: string; caption?: string; reply_to_message_id?: number | null; message_thread_id?: number }
  | { command: "register_agent"; endpoint: AgentEndpoint; session_token?: string }
  | { command: "remove_agent"; agent_id: string }
  | { command: "connect_agent"; agent_id: string; session_token?: string }
  | { command: "disconnect_agent"; agent_id: string }
  | { command: "send_agent_message"; agent_id: string; session_id?: string; text: string }
  | { command: "respond_agent_prompt"; agent_id: string; request_id: string; result: unknown }
  | { command: "list_agent_profiles"; agent_id: string }
  | { command: "load_agent_transcript"; agent_id: string; session_id: string; cursor?: string; limit?: number }
  | { command: "list_subagents"; agent_id: string }
  | { command: "tail_subagent"; agent_id: string; subagent_id: string }
  | { command: "steer_subagent"; agent_id: string; subagent_id: string; message: string }
  | { command: "interrupt_subagent"; agent_id: string; subagent_id: string }
  | { command: "get_snapshot" };

export type CoreEvent =
  | { event: "state_updated"; snapshot: AppStateSnapshot }
  | { event: "account_switched"; account_id: string }
  | { event: "auth_state_changed"; account_id: string; state: AuthorizationState }
  | { event: "chat_updated"; chat: ChatSummary }
  | { event: "messages_updated"; chat_id: number; messages: Message[]; has_more_history: boolean; oldest_message_id?: number | null }
  | { event: "secret_chat_updated"; secret_chat: SecretChat }
  | { event: "secret_fingerprint_ready"; secret_chat_id: number; fingerprint: SecretChatFingerprint }
  | { event: "topic_updated"; chat_id: number; topic: TopicView }
  | { event: "bot_topic_degraded"; chat_id: number; reason: string }
  | { event: "sponsored_messages_loaded"; chat_id: number; messages: SponsoredMessageView[] }
  | { event: "draft_stream_updated"; draft: DraftStreamView }
  | { event: "media_updated"; file: MediaFileView }
  | { event: "agent_plane_updated"; session: AgentSessionView }
  | { event: "agent_prompt_received"; agent_id: string; request: ServerPromptRequest }
  | { event: "agent_error"; agent_id?: string | null; message: string }
  | { event: "telegram_error"; chat_id?: number | null; message: string }
  | { event: "index_salvaged"; path: string; reason: string }
  | { event: "command_ack"; command: string; correlation_id: string; detail: unknown };

export type PlaneMode = "telegram" | "hermes" | "split";
