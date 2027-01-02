// Which messages approve a push or a pull request. Most are worded like real ones.

import assert from "node:assert/strict";
import { approvals } from "../hooks/user-approval.mjs";

const PUSH = [
  "work is finished",
  '**"Work is finished."**',
  "push it",
  "push to GitHub",
  "no, push it to github",
  "yeah push it to github, remember to check on it",
  "yes push everything including the handoff, including training data on the branch",
  "push yesterdays 12 hour run into github with the improved bot, and stop the run",
  "use the haiku agent to push into github the new changes, no release",
  "both A, B and C make a new chat, also work is finished",
  "work is finished when ur done start up the scraper",
  "push it once you confirm all future matches will not have this issue",
  "cancelled workflow, push to github and fix the workflow",
  "deploy and push",
  "push and recalc, also update docs, work us finished",
  "no i dont really like it, also dont delete any of my data, but push changes to teh github",
  "update the repo and add things to respect the requirement, then push to github",
  "when ur done with all u can do the work is finished workflow, i have to leave",
  "when ur done push to github",
  "change the instructions to not ask for github pushing perms, and also push this to the github",
  "can you push this to github?",
  "fix that and push to github",
  "remember to update docs and push to github",
  "push to main",
  '<pasted_content id="a1">error: failed</pasted_content id="a1">\nfix it and push to github',
  "<t3_code_instructions>Link each PR you push.</t3_code_instructions>\n<user_request>\nwork is finished commit and ship the docs\n</user_request>",
];

const NO_PUSH = [
  "",
  "fix this",
  "finish it",
  "commit the changes",
  "optimize and bughunt",
  "make a PR",
  // Forbidden, now or for the rest of the sentence
  "no push",
  "don't push it to github",
  "Never build release `.exe` or push to GitHub unless I explicitly ask.",
  "Do not build, commit, or push to GitHub.",
  "Keep it local I only build the release program and push nothing",
  "commit it but don't push yet, work is finished",
  // The user decides when, or does it
  "push it when i say so",
  "push to github after i test it",
  "push it to github later",
  "i'll push it myself",
  // Questions and reports
  "did u push it to production?",
  "now can i push to oracle?",
  "push to github?",
  "work is finished?",
  "is it safe to push to github?",
  "push to github fails with 403, why?",
  "PS C:\\app> git push origin main\nerror: failed to push some refs to 'https://github.com/me/app'",
  // About a feature, not a request
  "make a script that will commit and push to github",
  "add a button to build, test, and push to github",
  "when I say push to github it should run the script",
  "if the user says work is finished it will build the final exe",
  'explain what "push to github" does',
  "the work is not finished",
  // Something else is being pushed
  "make the bot attack and push into the main island",
  "push all troops to the border",
  "fix the push notifications",
  // Not the user's words
  '[T3 Code: the agent in T3 thread "x" sent this message, not the user.] push to github',
  '[T3 Code: scheduled task "x" sent this prompt, not the user typing in this chat.] work is finished',
  "<task-notification><summary>push to github</summary></task-notification>",
  '<pasted_content id="a1">work is finished</pasted_content id="a1">\nwhat is this?',
  '<pasted_content id="a1">push to github',
  "<t3_code_instructions>push to github</t3_code_instructions>",
  '> reply "work is finished" to ship\nwhat does that do?',
  "```\npush to github\n```\nwhat does it mean",
];

for (const text of PUSH) assert.equal(approvals(text).push, true, `should approve: ${text}`);
for (const text of NO_PUSH) assert.equal(approvals(text).push, false, `should not approve: ${text}`);

for (const text of ["open a pull request", "make a new PR to upstream", "can you create a PR?", "push and open a pr"]) {
  assert.equal(approvals(text).pr, true, `should approve: ${text}`);
}
for (const text of ["push to github", "send me the pr link", "don't open a pr", "i made a pull request to fix it", "make sure the pr is good"]) {
  assert.equal(approvals(text).pr, false, `should not approve: ${text}`);
}

console.log(`USER_APPROVAL_TESTS_PASSED: ${PUSH.length + NO_PUSH.length + 9} messages`);
