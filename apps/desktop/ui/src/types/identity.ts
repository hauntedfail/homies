// Identity tab and identity file wire contracts matching homies-core and homies-hermes.

export type InspectorTab = "overview" | "identity" | "activity";

export type IdentityFileId = "SOUL.md" | "IDENTITY.md" | "MEMORY.md" | "USER.md";

export interface IdentityFileReadResult {
  available: boolean;
  writable: boolean;
  content?: string | null;
  updated_at?: string | null;
  reason?: string | null;
}

export interface IdentityFileWriteResult {
  ok: boolean;
  content: string;
  updated_at?: string | null;
}
