import { describe, expect, test } from "bun:test";
import { notificationForClaude, notificationForCodex, notificationCommand, sendNotification } from "../../ai/shared/hooks/notification.mjs";
import { check as notifyStop } from "../../ai/shared/hooks/checks/desktop-notify-stop.mjs";

describe("desktop notifications", () => {
  test("notifies for a completed main-agent response without exposing its text", () => {
    const sent = [];
    const send = value => sent.push(value);
    expect(notifyStop({ hook_event_name: "Stop", last_assistant_message: "Private response" }, { send })).toBeNull();
    expect(sent).toEqual([{ title: "Claude Code", body: "Claude responded." }]);
    notifyStop({ hook_event_name: "Stop", last_assistant_message: "" }, { send });
    notifyStop({ hook_event_name: "SubagentStop", last_assistant_message: "Done" }, { send });
    expect(sent).toHaveLength(1);
  });
  test("maps Claude and Codex events and ignores malformed input", () => {
    expect(notificationForClaude({ hook_event_name: "Notification", title: "Approval", message: "Proceed?" })).toEqual({ title: "Approval", body: "Proceed?" });
    expect(notificationForClaude({ hook_event_name: "Notification", message: "" })).toBeNull();
    expect(notificationForCodex({ type: "agent-turn-complete", "last-assistant-message": "Done" })).toEqual({ title: "Codex", body: "Done" });
    expect(notificationForCodex({ type: "other" })).toBeNull();
  });
  test("passes untrusted text as data on each platform", () => {
    const value = { title: "A'; $(bad)", body: "B\"\n$env:SECRET" };
    expect(notificationCommand(value, "win32").env.DOTFILES_NOTIFY_BODY).toBe(value.body);
    expect(notificationCommand(value, "win32").args.join(" ")).not.toContain(value.body);
    expect(notificationCommand(value, "darwin").args.slice(-2)).toEqual([value.title, value.body]);
    expect(notificationCommand(value, "linux").args).toEqual(["--", value.title, value.body]);
    expect(notificationCommand(value, "other")).toBeNull();
  });
  test("detaches and fails open when a notification cannot start", () => {
    let called = false;
    const spawned = (_cmd, _args, options) => { called = options.detached && options.windowsHide; return { on() {}, unref() {} }; };
    expect(sendNotification({ title: "t", body: "b" }, { platform: "linux", spawnProcess: spawned })).toBe(true);
    expect(called).toBe(true);
    expect(sendNotification({ title: "t", body: "b" }, { platform: "linux", spawnProcess: () => { throw Error("missing"); } })).toBe(false);
  });
});
