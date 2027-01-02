import React from "react";
import { humanBytes } from "../format.js";

function formatDownloadDetail(status) {
  const parts = [];
  if (status.version) parts.push(`Diskern ${status.version}`);
  const downloaded = Number(status.downloadedBytes ?? 0);
  const total = Number(status.totalBytes ?? 0);
  if (total > 0 && downloaded >= 0) {
    const pct = Math.min(100, Math.round((downloaded / total) * 100));
    parts.push(`${pct}% (${humanBytes(downloaded)} / ${humanBytes(total)})`);
  } else if (downloaded > 0) {
    parts.push(humanBytes(downloaded));
  }
  return parts.length > 0 ? parts.join(" · ") : null;
}

/**
 * Copy for each phase the update checker publishes. The title says what is
 * happening; the detail — when there is one — says which version it is
 * happening to, or what comes next. Tone follows the scan panel: calm and
 * plain, never alarming.
 */
const UPDATE_PHASES = {
  checking: { title: "Checking for updates…" },
  downloading: {
    title: "Downloading update…",
    detail: formatDownloadDetail,
  },
  deferred: {
    title: "Will update after the current operation finishes",
    detail: (s) => s.version && `Diskern ${s.version} is downloaded`,
  },
  ready: {
    title: "Update ready to install",
    detail: (s) => s.version && `Diskern ${s.version}`,
  },
  installing: {
    title: "Installing update…",
    detail: "Diskern will restart when it finishes",
  },
  failed: { title: "Update failed — you can keep using Diskern" },
};

/**
 * A small corner toast for the auto-updater. Checking, downloading, waiting
 * on running work, installing and failing each get a quiet line, so the
 * "Restart to update?" dialog never appears out of nowhere and a deferred
 * or failed update never reads as a frozen app.
 *
 * It is status-only, in a fixed corner, so nothing it shows can block or
 * shift the app — the install decision itself still belongs to the confirm
 * dialog. Only a failed update lingers, and it gets a dismiss button;
 * every other phase clears itself when the checker moves on.
 */
export default function UpdateStatus({ status, onDismiss }) {
  if (!status) return null;
  const phase = UPDATE_PHASES[status.phase] ?? { title: String(status.phase) };
  const detail =
    typeof phase.detail === "function" ? phase.detail(status) : phase.detail;
  const totalBytes = Number(status.totalBytes ?? 0);
  const downloadedBytes = Number(status.downloadedBytes ?? 0);
  const downloadRatio =
    totalBytes > 0
      ? Math.min(1, Math.max(0, downloadedBytes / totalBytes))
      : null;

  return (
    <div className={`update-status update-${status.phase}`} role="status">
      {/* Decorative — the text already says what's happening. */}
      <span className="update-dot" aria-hidden="true" />
      <div className="update-copy">
        <p className="update-title">{phase.title}</p>
        {detail && <p className="update-detail">{detail}</p>}
        {status.phase === "downloading" && (
          <div className="update-progress-track" aria-hidden="true">
            {downloadRatio !== null ? (
              <div
                className="update-progress-fill"
                style={{ transform: `scaleX(${downloadRatio})` }}
              />
            ) : (
              <div className="update-progress-indeterminate" />
            )}
          </div>
        )}
      </div>
      {status.phase === "failed" && (
        <button className="update-dismiss" onClick={onDismiss}>
          Dismiss
        </button>
      )}
    </div>
  );
}
