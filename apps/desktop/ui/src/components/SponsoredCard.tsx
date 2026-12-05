import type { CoreCommand, SponsoredMessageView } from "../types/core";
import { FormattedTextView } from "./FormattedTextView";

interface SponsoredCardProps {
  item: SponsoredMessageView;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

export function SponsoredCard({ item, onDispatch }: SponsoredCardProps) {
  const { message } = item;

  const renderBody = () => {
    if (message.content.kind === "text") {
      return <FormattedTextView value={message.content.text} />;
    }
    if ("caption" in message.content && message.content.caption) {
      return <FormattedTextView value={message.content.caption} />;
    }
    return <span>Official sponsored channel content</span>;
  };

  return (
    <article className="sponsored-card" aria-label="Sponsored Message">
      <div className="row-between">
        <div className="row">
          <span className="badge badge-accent">Sponsored</span>
          <strong>{message.sponsor_title}</strong>
          {message.is_recommended && <span className="badge">Recommended</span>}
        </div>
        <button
          type="button"
          className="btn"
          onClick={() =>
            void onDispatch({
              command: "view_sponsored_message",
              chat_id: item.chat_id,
              message_id: message.message_id,
              is_media_click: false,
              from_fullscreen: false,
            })
          }
        >
          {item.viewed ? "Viewed" : "Open / Mark Viewed"}
        </button>
      </div>

      <div>{renderBody()}</div>

      {message.additional_info && <div className="pane-subtitle">{message.additional_info}</div>}
    </article>
  );
}
