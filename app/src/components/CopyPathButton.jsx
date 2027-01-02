import React, { useEffect, useRef, useState } from "react";

const COPIED_MS = 1500;

/**
 * Copies one exact path. The label swaps to "Copied" for a moment, and a
 * refused clipboard shows a calm note under the button, so a failure stays
 * on its own row instead of becoming a global error.
 */
export default function CopyPathButton({ path }) {
  const [phase, setPhase] = useState("idle"); // idle | copied | failed
  const timer = useRef(null);
  // Counts clicks, so a slow clipboard answer that a newer click or an
  // unmount has overtaken can't change the label or start a timer.
  const latest = useRef(0);

  useEffect(() => () => {
    latest.current += 1;
    clearTimeout(timer.current);
  }, []);

  async function copy() {
    const attempt = ++latest.current;
    clearTimeout(timer.current);
    let next = "copied";
    try {
      await navigator.clipboard.writeText(path);
    } catch {
      next = "failed";
    }
    if (attempt !== latest.current) return;
    setPhase(next);
    if (next === "copied") timer.current = setTimeout(() => setPhase("idle"), COPIED_MS);
  }

  return (
    <span className="copy-path">
      <button type="button" className="copy-btn" onClick={copy}>
        {phase === "copied" ? "Copied" : "Copy path"}
      </button>
      {/* Always mounted, so screen readers hear the change when it comes. */}
      <span role="status" className={phase === "failed" ? "copy-failed" : "sr-only"}>
        {phase === "copied" && "Path copied"}
        {phase === "failed" && "Couldn't copy. Select the path instead."}
      </span>
    </span>
  );
}
