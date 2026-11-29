/**
 * Deny Bash commands that poll with a sleep loop or `watch -n`.
 *
 * Event: PreToolUse, tool Bash. Reads tool_input.command.
 * Quoted text, heredoc bodies and comments are ignored.
 */

export const MESSAGE =
  "Sleep loops are denied. Run the command in the foreground if it fits the tool timeout; " +
  "otherwise run it in the background once and wait for its completion notice.";

const MAX_INPUT = 64 * 1024;
const SEPARATORS = new Set([";", "&", "|", "(", ")", "`"]);
const QUOTED = "\0";
const SKIPPED = new Set(["then", "else", "elif", "if", "{", "!", "time", "exec", "command"]);
const LOOP_OPENERS = new Set(["while", "until", "for"]);

function tokenise(src) {
  const commands = [];
  let words = [];
  let word = "";
  const heredocs = [];
  const endWord = () => {
    if (word) words.push(word);
    word = "";
  };
  const endCommand = () => {
    endWord();
    if (words.length) commands.push(words);
    words = [];
  };
  let i = 0;
  while (i < src.length) {
    const c = src[i];
    if (c === "'" || c === '"') {
      i++;
      while (i < src.length && src[i] !== c) i += c === '"' && src[i] === "\\" ? 2 : 1;
      i++;
      word += QUOTED;
    } else if (c === "\\") {
      i += 2;
      if (src[i - 1] !== "\n") word += QUOTED;
    } else if (c === "#" && !word) {
      const eol = src.indexOf("\n", i);
      i = eol < 0 ? src.length : eol;
    } else if (c === "<" && src[i + 1] === "<" && src[i + 2] !== "<") {
      const m = /^<<(-?)[ \t]*(['"]?)([^\s;&|()<>'"]+)\2/.exec(src.slice(i, i + 200));
      if (m) {
        heredocs.push(m[3]);
        i += m[0].length;
      } else i += 2;
    } else if (c === "\n") {
      endCommand();
      i++;
      for (const terminator of heredocs.splice(0)) {
        while (i < src.length) {
          const eol = src.indexOf("\n", i);
          const line = src.slice(i, eol < 0 ? src.length : eol).trim();
          i = eol < 0 ? src.length : eol + 1;
          if (line === terminator) break;
        }
      }
    } else if (SEPARATORS.has(c)) {
      endCommand();
      i++;
    } else if (c === " " || c === "\t" || c === "\r") {
      endWord();
      i++;
    } else {
      word += c;
      i++;
    }
  }
  endCommand();
  return commands;
}

function watchHasInterval(args) {
  for (const arg of args) {
    if (!arg.startsWith("-") || arg === "--") return false;
    if (arg === "--interval" || arg.startsWith("--interval=")) return true;
    if (/^-[A-Za-z]*n/.test(arg)) return true;
  }
  return false;
}

export function isPolling(command) {
  const src = String(command);
  if (src.length > MAX_INPUT) return false;
  let pending = 0;
  let depth = 0;
  for (const words of tokenise(src)) {
    for (let i = 0; i < words.length; i++) {
      const word = words[i].slice(words[i].lastIndexOf("/") + 1);
      if (word === "do") {
        if (pending > 0) {
          pending--;
          depth++;
        }
      } else if (word === "done") {
        depth = Math.max(0, depth - 1);
        break;
      } else if (LOOP_OPENERS.has(word)) {
        pending++;
        break;
      } else if (word === "timeout" || word === "nice") {
        while (words[i + 1]?.startsWith("-")) i++;
        if (word === "timeout" || words[i] === "-n") i++;
      } else if (!SKIPPED.has(word) && !/^\w+=/.test(word)) {
        if (word === "sleep" && depth > 0) return true;
        if (word === "watch" && watchHasInterval(words.slice(i + 1))) return true;
        break;
      }
    }
  }
  return false;
}

export function check(event) {
  const command = event?.tool_input?.command;
  if (event?.tool_name !== "Bash" || typeof command !== "string") return null;
  return isPolling(command) ? { deny: MESSAGE, message: "no-poll-loops: sleep loop denied" } : null;
}
