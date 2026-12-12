import type { QueuedOfflinePrompt } from "../hooks/useComposerSubmit";
import type { GatewayView } from "../types/core";

interface ComposerStatusBarsProps {
  sendError: string | null;
  onClearSendError: () => void;
  hasAttachments: boolean;
  attachmentsAllowed: boolean;
  onClearAttachments: () => void;
  activeGateway: GatewayView | null;
  offlineQueue: QueuedOfflinePrompt[];
  submitting: boolean;
  canQueueText: boolean;
  onQueueOffline: () => void;
  onCancelOffline: (intentId: string) => void;
  onReconnectGateway?: (gatewayId: string) => Promise<void>;
}

export function ComposerStatusBars({
  sendError,
  onClearSendError,
  hasAttachments,
  attachmentsAllowed,
  onClearAttachments,
  activeGateway,
  offlineQueue,
  submitting,
  canQueueText,
  onQueueOffline,
  onCancelOffline,
  onReconnectGateway,
}: ComposerStatusBarsProps) {
  const showOffline = Boolean(activeGateway && !activeGateway.connected) || offlineQueue.length > 0;
  if (!sendError && !showOffline) return null;

  return (
    <>
      {sendError && (
        <div className="composer-error-bar" role="alert">
          <span className="composer-error-text">{sendError}</span>
          <div className="composer-inline-actions">
            {hasAttachments && !attachmentsAllowed && (
              <button
                type="button"
                className="btn-subtle-action"
                onClick={() => {
                  onClearAttachments();
                  onClearSendError();
                }}
              >
                Remove attachments
              </button>
            )}
            <button type="button" className="btn-subtle-action" onClick={onClearSendError}>
              Dismiss
            </button>
          </div>
        </div>
      )}

      {showOffline && (
        <div className="composer-offline-bar" role="status" data-testid="composer-offline-bar">
          {activeGateway && !activeGateway.connected && (
            <div className="composer-offline-head">
              <span>Gateway offline — {activeGateway.display_name} is disconnected.</span>
              <div className="composer-inline-actions">
                <button
                  type="button"
                  className="btn-subtle-action"
                  disabled={!canQueueText || submitting}
                  onClick={onQueueOffline}
                >
                  Queue for reconnect
                </button>
                {onReconnectGateway && (
                  <button
                    type="button"
                    className="btn-subtle-action"
                    onClick={() => void onReconnectGateway(activeGateway.gateway_id)}
                  >
                    Reconnect
                  </button>
                )}
              </div>
            </div>
          )}

          {offlineQueue.length > 0 && (
            <div className="composer-offline-queue">
              {offlineQueue.map((item) => (
                <div key={item.intentId} className="composer-offline-item">
                  <span className="status-tag warn">Queued (offline)</span>
                  <span className="composer-offline-item-text">{item.text}</span>
                  <button
                    type="button"
                    className="btn-subtle-action"
                    onClick={() => onCancelOffline(item.intentId)}
                  >
                    Cancel
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </>
  );
}
