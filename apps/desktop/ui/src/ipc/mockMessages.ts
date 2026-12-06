import type { Message } from "../types/core";

export function createInitialMockMessages(now: number): Record<number, Message[]> {
  const dmMessages: Message[] = [
    {
      id: 5001,
      chat_id: 1001,
      message_thread_id: 0,
      sender: { kind: "user", user_id: 201 },
      is_outgoing: false,
      date: now - 900,
      edit_date: 0,
      reply_to_message_id: null,
      content: {
        kind: "text",
        text: {
          text: "Release checklist: verify zero telemetry, inspect secret spoiler, and run cargo test --workspace. Reference channel: @homies_dev",
          entities: [
            { offset: 0, length: 17, entity_type: { kind: "bold" } },
            { offset: 19, length: 21, entity_type: { kind: "italic" } },
            { offset: 50, length: 14, entity_type: { kind: "spoiler" } },
            { offset: 74, length: 22, entity_type: { kind: "code" } },
            { offset: 117, length: 11, entity_type: { kind: "mention" } },
          ],
        },
      },
      reply_markup: {
        kind: "inline_keyboard",
        rows: [
          [
            { kind: "callback", text: "Acknowledge Build", data: "YWNrX2J1aWxk" },
            { kind: "callback", text: "Inspect Logs", data: "aW5zcGVjdF9sb2dz" },
          ],
        ],
      },
      reactions: [
        { emoji: "+1", total_count: 2, is_chosen: true },
        { emoji: "OK", total_count: 1, is_chosen: false },
      ],
    },
    {
      id: 5002,
      chat_id: 1001,
      message_thread_id: 0,
      sender: { kind: "user", user_id: 101 },
      is_outgoing: true,
      date: now - 600,
      edit_date: now - 540,
      reply_to_message_id: 5001,
      content: {
        kind: "text",
        text: {
          text: "All four crates passed.\nfn verify_pfs() -> bool { true }\nSee release notes for details.",
          entities: [
            { offset: 24, length: 32, entity_type: { kind: "pre_code", language: "rust" } },
            {
              offset: 61,
              length: 13,
              entity_type: { kind: "text_url", url: "tg://resolve?domain=homies_releases" },
            },
          ],
        },
      },
      reply_markup: null,
      reactions: [],
    },
    {
      id: 5004,
      chat_id: 1001,
      message_thread_id: 0,
      sender: { kind: "user", user_id: 201 },
      is_outgoing: false,
      date: now - 420,
      edit_date: 0,
      reply_to_message_id: null,
      content: {
        kind: "photo",
        file_id: 7001,
        caption: {
          text: "Floating Liquid Glass surface pass — click to inspect in Lightbox.",
          entities: [],
        },
        has_spoiler: false,
      },
      reply_markup: null,
      reactions: [{ emoji: "+1", total_count: 3, is_chosen: false }],
    },
    {
      id: 5005,
      chat_id: 1001,
      message_thread_id: 0,
      sender: { kind: "user", user_id: 201 },
      is_outgoing: false,
      date: now - 360,
      edit_date: 0,
      reply_to_message_id: null,
      content: {
        kind: "voice_note",
        file_id: 7002,
        duration: 14,
        waveform: "AQIDBAUGBwgJCgsMDQ4PEBESExQ=",
        caption: { text: "", entities: [] },
      },
      reply_markup: null,
      reactions: [],
    },
    {
      id: 5003,
      chat_id: 1001,
      message_thread_id: 0,
      sender: { kind: "user", user_id: 201 },
      is_outgoing: false,
      date: now - 300,
      edit_date: 0,
      reply_to_message_id: null,
      content: {
        kind: "poll",
        poll: {
          id: 901,
          question: "Target first desktop release platform?",
          options: [
            { text: "macOS Apple Silicon (LiquidGlass)", voter_count: 6, vote_percentage: 60, is_chosen: true },
            { text: "Windows 11 x64 (Mica)", voter_count: 4, vote_percentage: 40, is_chosen: false },
          ],
          total_voter_count: 10,
          is_anonymous: false,
          is_closed: false,
          allow_multiple_answers: false,
          is_quiz: false,
        },
      },
      reply_markup: null,
      reactions: [],
    },
  ];

  const secretMessages: Message[] = [
    {
      id: 6001,
      chat_id: 1002,
      message_thread_id: 0,
      sender: { kind: "user", user_id: 202 },
      is_outgoing: false,
      date: now - 420,
      edit_date: 0,
      reply_to_message_id: null,
      content: {
        kind: "text",
        text: {
          text: "Key fingerprint verified out-of-band. Media stays sealed in ChaCha20-Poly1305 vault.",
          entities: [],
        },
      },
      reply_markup: null,
      reactions: [],
    },
    {
      id: 6002,
      chat_id: 1002,
      message_thread_id: 0,
      sender: { kind: "user", user_id: 202 },
      is_outgoing: false,
      date: now - 240,
      edit_date: 0,
      reply_to_message_id: null,
      content: {
        kind: "document",
        file_id: 8801,
        file_name: "audit-keys.bin",
        mime_type: "application/octet-stream",
        caption: { text: "Encrypted archive sealed to local vault", entities: [] },
      },
      reply_markup: null,
      reactions: [],
    },
    {
      id: 6004,
      chat_id: 1002,
      message_thread_id: 0,
      sender: { kind: "user", user_id: 202 },
      is_outgoing: false,
      date: now - 180,
      edit_date: 0,
      reply_to_message_id: null,
      content: {
        kind: "photo",
        file_id: 8802,
        caption: { text: "Vault-decrypted topology diagram (never written plaintext to disk)", entities: [] },
        has_spoiler: false,
      },
      reply_markup: null,
      reactions: [],
    },
    {
      id: 6003,
      chat_id: 1002,
      message_thread_id: 0,
      sender: { kind: "user", user_id: 202 },
      is_outgoing: false,
      date: now - 120,
      edit_date: 0,
      reply_to_message_id: null,
      content: { kind: "screenshot_taken" },
      reply_markup: null,
      reactions: [],
    },
  ];

  const forumMessages: Message[] = [
    {
      id: 7001,
      chat_id: 1003,
      message_thread_id: 1,
      sender: { kind: "user", user_id: 203 },
      is_outgoing: false,
      date: now - 1200,
      edit_date: 0,
      reply_to_message_id: null,
      content: {
        kind: "text",
        text: { text: "Welcome to General. Use topic threads for release tasks.", entities: [] },
      },
      reply_markup: null,
      reactions: [],
    },
    {
      id: 7002,
      chat_id: 1003,
      message_thread_id: 101,
      sender: { kind: "user", user_id: 204 },
      is_outgoing: false,
      date: now - 500,
      edit_date: 0,
      reply_to_message_id: null,
      content: {
        kind: "text",
        text: { text: "TDLib 1.8.71 LTO build script verified on arm64 and x64.", entities: [] },
      },
      reply_markup: null,
      reactions: [],
    },
  ];

  const botMessages: Message[] = [
    {
      id: 8001,
      chat_id: 1004,
      message_thread_id: 201,
      sender: { kind: "user", user_id: 9001 },
      is_outgoing: false,
      date: now - 180,
      edit_date: 0,
      reply_to_message_id: null,
      content: {
        kind: "text",
        text: { text: "Deploy pipeline topic active. Use /status or /deploy to trigger checks.", entities: [] },
      },
      reply_markup: null,
      reactions: [],
    },
  ];

  const channelMessages: Message[] = [
    {
      id: 9000,
      chat_id: 1005,
      message_thread_id: 0,
      sender: { kind: "chat", chat_id: 1005 },
      is_outgoing: false,
      date: now - 2600,
      edit_date: 0,
      reply_to_message_id: null,
      content: {
        kind: "photo",
        file_id: 9010,
        caption: {
          text: "TDLib 1.8.71 release overview — direct FFI media streaming and topic threads.",
          entities: [{ offset: 0, length: 12, entity_type: { kind: "bold" } }],
        },
        has_spoiler: false,
      },
      reply_markup: null,
      reactions: [{ emoji: "+1", total_count: 24, is_chosen: true }],
    },
    {
      id: 9001,
      chat_id: 1005,
      message_thread_id: 0,
      sender: { kind: "chat", chat_id: 1005 },
      is_outgoing: false,
      date: now - 2400,
      edit_date: 0,
      reply_to_message_id: null,
      content: {
        kind: "text",
        text: {
          text: "TDLib 1.8.71 introduces streaming pending text drafts and Bot Threaded Mode topics.",
          entities: [{ offset: 0, length: 12, entity_type: { kind: "bold" } }],
        },
      },
      reply_markup: null,
      reactions: [{ emoji: "FIRE", total_count: 18, is_chosen: false }],
    },
  ];

  return {
    1001: dmMessages,
    1002: secretMessages,
    1003: forumMessages,
    1004: botMessages,
    1005: channelMessages,
  };
}
