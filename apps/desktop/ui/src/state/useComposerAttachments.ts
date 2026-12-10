import { useRef, useState, type ChangeEvent } from "react";
import type { ComposerAttachment } from "../types/core";

const MAX_ATTACHMENT_BYTES = 25 * 1024 * 1024;

function readAttachment(file: File): Promise<ComposerAttachment> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result !== "string") {
        reject(new Error("Could not read attachment."));
        return;
      }
      const comma = reader.result.indexOf(",");
      resolve({
        id: `${Date.now()}-${Math.random().toString(36).slice(2)}`,
        name: file.name || "attachment",
        mime: file.type || "application/octet-stream",
        size: file.size,
        dataUrl: reader.result,
        dataBase64: comma >= 0 ? reader.result.slice(comma + 1) : reader.result,
      });
    };
    reader.onerror = () => reject(new Error("Could not read attachment."));
    reader.readAsDataURL(file);
  });
}

export function useComposerAttachments() {
  const [attachments, setAttachments] = useState<ComposerAttachment[]>([]);
  const [attachmentError, setAttachmentError] = useState<string | null>(null);
  const fileInputRef = useRef<HTMLInputElement>(null);

  const addFiles = async (files: FileList | File[]) => {
    const list = Array.from(files);
    if (list.length === 0) return;
    const existingBytes = attachments.reduce((sum, item) => sum + item.size, 0);
    const incomingBytes = list.reduce((sum, file) => sum + file.size, 0);
    if (existingBytes + incomingBytes > MAX_ATTACHMENT_BYTES) {
      setAttachmentError("Attachments must total 25 MB or less.");
      return;
    }
    try {
      const read = await Promise.all(list.map((file) => readAttachment(file)));
      setAttachments((prev) => [...prev, ...read]);
      setAttachmentError(null);
    } catch (error) {
      setAttachmentError(error instanceof Error ? error.message : String(error));
    }
  };

  const handleFileChange = (event: ChangeEvent<HTMLInputElement>) => {
    void addFiles(event.target.files ?? []);
    event.target.value = "";
  };

  const removeAttachment = (id: string) => {
    setAttachments((prev) => prev.filter((item) => item.id !== id));
  };

  const clearAttachments = () => {
    setAttachments([]);
    setAttachmentError(null);
  };

  return {
    attachments,
    attachmentError,
    fileInputRef,
    addFiles,
    handleFileChange,
    removeAttachment,
    clearAttachments,
  };
}
