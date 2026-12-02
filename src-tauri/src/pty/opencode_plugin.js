// termo-agent-hook: written by Termo. Reports this OpenCode session's state
// (working, waiting for you, done) to the Termo tab it runs in, the way its
// hooks do for the other agents. Outside a Termo console it does nothing.
// Turn it off in Termo: Preferences → OpenCode; or delete this file.
import { spawn } from "node:child_process";

export const TermoPlugin = async ({ directory }) => {
  const exe = process.env.TERMO_EXE;
  if (!exe || !process.env.TERMO_EVENTS_DIR || !process.env.TERMO_SESSION_ID) return {};

  // Subagents run in sessions of their own: their turns aren't the tab's.
  const children = new Set();
  let main = null;
  let last = "";

  const send = (event, payload) => {
    // A state repeats on every status tick: only changes are worth a process.
    const key = `${event}:${payload.session_id ?? ""}`;
    if (key === last && event !== "PreToolUse") return;
    last = key;
    try {
      const child = spawn(exe, ["--agent-hook", "opencode", event], {
        stdio: ["pipe", "ignore", "ignore"],
        windowsHide: true,
      });
      child.on("error", () => {});
      child.stdin.on("error", () => {});
      child.stdin.end(JSON.stringify({ cwd: directory, ...payload }));
    } catch {
      // Never in OpenCode's way.
    }
  };

  const own = (id) => !!id && !children.has(id) && (main === null || id === main);

  return {
    event: async ({ event }) => {
      const p = event.properties ?? {};
      switch (event.type) {
        case "session.created": {
          const info = p.info ?? {};
          if (info.parentID) {
            children.add(info.id);
            return;
          }
          main = info.id;
          send("SessionStart", { session_id: info.id });
          return;
        }
        case "session.status":
          if (own(p.sessionID) && p.status?.type === "busy") send("UserPromptSubmit", { session_id: p.sessionID });
          return;
        case "session.idle":
          if (own(p.sessionID)) send("Stop", { session_id: p.sessionID });
          return;
        case "session.error": {
          if (p.sessionID && !own(p.sessionID)) return;
          const name = p.error?.name ?? "";
          if (name === "MessageAbortedError") {
            send("Interrupt", { session_id: p.sessionID ?? main });
          } else {
            const message = p.error?.data?.message ?? name;
            send("StopFailure", { session_id: p.sessionID ?? main, error: String(message).slice(0, 500) });
          }
          return;
        }
        case "permission.asked":
        case "permission.updated":
        case "question.asked":
          if (own(p.sessionID)) {
            send("PermissionRequest", { session_id: p.sessionID, tool_name: p.type ?? p.permission ?? "", message: p.title ?? "" });
          }
          return;
        case "permission.replied":
        case "question.replied":
        case "question.rejected":
          if (own(p.sessionID)) send("PreToolUse", { session_id: p.sessionID });
          return;
        case "session.deleted":
          if (p.info?.id && p.info.id === main) send("SessionEnd", { session_id: main });
          return;
      }
    },
    "tool.execute.before": async (input) => {
      if (own(input.sessionID)) send("PreToolUse", { session_id: input.sessionID, tool_name: input.tool });
    },
  };
};
