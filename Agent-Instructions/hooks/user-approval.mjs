// Finds out whether the user's own message asks for a push or a pull request, so the safety
// guard does not ask again about something the user just requested.
//
// When in doubt the answer is no, and the guard asks as usual.

import fs from "node:fs";
import os from "node:os";
import path from "node:path";

/** Folder in the temp directory for the notes below. The guard keeps agents out of it. */
export const APPROVAL_FOLDER = "vibemaxxer-approvals";

// Negations hold until the end of the sentence: "do not build, commit or push".
const NOT = /\b(?:no|not|never|nothing|none|nor|without|dont|don't|cant|can't|cannot|wont|won't|shouldnt|shouldn't|avoid|stop|skip|before|until|unless)\b/;
// Describes a feature or another person: "a script that will commit and push".
const ABOUT = /\b(?:(?<!\b(?:remember|sure|agents?|you|u) )to|that(?! *$)|which|who|will|would|should|says?|when|how|why|(?<!\b(?:you|u) )can(?! (?:you|u)\b))\b/;
// A new instruction begins: "don't delete anything, but push it".
const FRESH = /^(?:but|then|also|instead)\b/;

const FILLER = "(?:yes|yeah|yea|yep|yup|sure|ok|okay|alright|great|perfect|good|nice|please|pls|plz|now|just|and|but|then|also|so|go ahead|first|finally|work (?:is|us) finished|(?:can|could) (?:you|u)|(?:you|u) can)";
// What may stand in front of "push" when the user asks for it.
const ASKED = [
  new RegExp(`^(?:${FILLER}\\s+)*$`),
  /\b(?:agents?|you|u) to $/,
  /^(?:when|once|after|if)\b(?!.*\b(?:i|i'm|im|we)\b).*\b(?:done|finished|ready|pass|passes|works?)\s+(?:then\s+)?$/,
];
// What may follow it: a place for code, or nothing that says something else is being pushed.
const TO_CODE = /\b(?:github|git|repos?|repository|remote|origin|branch|upstream|fork)\b|^(?:\s+(?:it|this|that|everything|all|(?:the\s+)?changes))?\s+to (?:main|master)\b/;
const BARE = /^(?:\s+(?:it|this|that|them|everything|all|(?:(?:all|the|my|these)\s+)*(?:changes|commits?|updates?|fixes|docs)))?\s*(?:\?|$|to$|(?:and|once|when|after|now|please|pls|with|including|too|also|then|if|so|u|you)\b)/;
// A report about a push: "push to github fails".
const REPORT = /\b(?:fail(?:s|ed|ing)?|gives|says|keeps|takes|does|doesnt|doesn't|didnt|didn't|isnt|isn't|is (?:broken|slow|not))\b/;
// The user decides the moment, or does it themselves.
const LATER = /\b(?:when|once|after|if|until|unless) (?:i|i'm|im|we)\b|\b(?:later|tomorrow|tonight|myself|manually|eventually|yet)\b/;

const FINISHED = /\bwork (?:is|us) finished\b/;
const ABOUT_FINISHED = /\b(?:the|says?|said|if|when|once|until|after|unless|what|does|how|phrase|reply|replying|typing)\b/;
const PULL_REQUEST = new RegExp(`^(?:${FILLER}\\s+)*(?:open|create|make|submit|raise)\\s+(?:(?:a|an|another|new|draft|my|one)\\s+)*(?:prs?|pull requests?)\\b`);

/** The words the user typed: no instructions added by T3 Code, pasted text, code or quotes. */
function ownWords(message) {
  let text = String(message ?? "");
  const request = text.match(/<user_request>([\s\S]*)<\/user_request>/i);
  if (request) text = request[1];
  else if (/<t3_code_instructions>/i.test(text)) return "";
  // Other agents and scheduled tasks write in the user's place.
  if (/^\s*\[T3 Code:/i.test(text)) return "";
  text = text.replace(/<([a-z][\w-]*)\b[^>]*>[\s\S]*?<\/\1\b[^>]*>/gi, "\n").replace(/```[\s\S]*?```/g, "\n").replace(/^\s*>.*$/gm, "");
  if (/<pasted_content/i.test(text)) return "";
  return text.toLowerCase().replace(/[\u2018\u2019]/g, "'").replace(/["\u201c\u201d`*_]/g, " ");
}

/** What the message approves: `{ push, pr }`. An explicit "don't push" overrules everything. */
export function approvals(message) {
  const found = { push: false, pr: false };
  const text = ownWords(message).replace(/^\s*(?:no|nah|nope)\s*,/, "");
  for (const sentence of text.replace(/([.!?])(?=\s|$)/g, "$1\n").split(/[\n;]+/)) {
    let negated = false;
    let about = false;
    for (const part of sentence.split(/,|:|\(|\)|\s-\s|(?=\b(?:and|but|then|also|instead)\b)/)) {
      const clause = part.trim().replace(/\s+/g, " ").replace(/[.!]+$/, "");
      if (FRESH.test(clause)) negated = about = false;
      const asksBack = clause.endsWith("?") && !/\b(?:can|could) (?:you|u)\b|\bplease\b|\bpls\b/.test(sentence);

      const at = clause.search(/\bpush\b/);
      const before = at < 0 ? clause : clause.slice(0, at);
      const after = at < 0 ? "" : clause.slice(at + 4);
      if (at >= 0) {
        if (negated || NOT.test(before) || /^ (?:nothing|none|no|never)\b/.test(after)) return { push: false, pr: false };
        const wanted = ASKED.some((r) => r.test(before)) && (TO_CODE.test(after) || BARE.test(after));
        if (wanted && !about && !asksBack && !REPORT.test(after) && !LATER.test(sentence)) found.push = true;
      }

      const finished = clause.search(FINISHED);
      if (finished >= 0 && !negated && !asksBack) {
        const lead = clause.slice(0, finished);
        if (/\b(?:do|run|start) the $/.test(lead) || !(NOT.test(lead) || ABOUT_FINISHED.test(lead))) found.push = true;
      }
      if (!negated && !about && !asksBack && PULL_REQUEST.test(clause)) found.pr = true;

      negated ||= NOT.test(clause);
      about ||= ABOUT.test(before);
    }
  }
  return found;
}

const noteFile = (session) => path.join(os.tmpdir(), APPROVAL_FOLDER, `${String(session || "default").replace(/[^\w-]/g, "_")}.json`);

/**
 * Notes what this message approves, replacing the previous note. For agents that report the
 * user's message only once. Stores the result, never the message.
 */
export function noteApprovals(session, message) {
  const file = noteFile(session);
  fs.rmSync(file, { force: true });
  const found = approvals(message);
  if (!found.push && !found.pr) return;
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, JSON.stringify(found));
}

export function notedApprovals(session) {
  try {
    return JSON.parse(fs.readFileSync(noteFile(session), "utf8"));
  } catch {
    return { push: false, pr: false };
  }
}
