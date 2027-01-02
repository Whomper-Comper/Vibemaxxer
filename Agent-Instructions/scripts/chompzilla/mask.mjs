// Hides passwords, tokens and keys. Part of ../chompzilla.mjs.

const HIDDEN = "***";

const BEGIN = "-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----";
const END = "-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----";
const KEY_BLOCK = new RegExp(`${BEGIN}(?:[\\s\\S]{0,20000}?${END}|[A-Za-z0-9+/=\\s\\\\]*)`, "g");
const KEY_END = new RegExp(`.*${END}`);

/** Secrets that are recognised by their shape. */
const TOKENS = [
  /\b(?:gh[pousr]_|github_pat_|glpat-|npm_|hf_|xox[a-z]-|xapp-)[\w-]{10,}/g, // GitHub, GitLab, npm, Hugging Face, Slack
  /\b(?:sk|rk|re|whsec)[-_](?=[\w-]*\d)[\w-]{16,}/g, // OpenAI, Anthropic, Stripe, Resend
  /\b(?:AKIA|ASIA)[A-Z0-9]{16}\b/g, // AWS
  /\bAIza[\w-]{30,}/g, // Google
  /\beyJ[\w-]{8,}\.[\w-]{8,}(?:\.[\w-]*)?/g, // JWT
  /\b[MNO][\w-]{22,27}\.[\w-]{6,7}\.[\w-]{27,}/g, // Discord bot; it starts with the Base64 of a number
  /(?<!\d)\d{8,10}:[\w-]{35}(?![\w-])/g, // Telegram bot
];
const WEBHOOK = /(\/api\/webhooks\/\d+\/|hooks\.slack\.com\/services\/)[\w/-]+/g;
const URL_LOGIN = /\b([a-z][a-z0-9+.-]{0,20}:\/\/)[^\s/:@"'<>]*:[^\s/"'<>]*@/gi;
const DSN_LOGIN = /(?<![^\s"'=(])[^\s:@/"']{1,64}:[^\s@"']{1,128}@(?=(?:tcp|udp|unix)\()/g;
const SCHEME = /\b(Bearer|Basic)(\s+)(?=[^\s"',]{0,80}[\d=+/._-])[\w.~+/=-]{8,}/g;

const SECRET_WORD = /^(?:secrets?|credentials?|cookies?|authorization|jwt|otp|mnemonic|.*(?:passw(?:or)?ds?|passphrase|passcode|secret|token|(?:api|secret|private|access|auth|encryption|signing|master)key))$/;
const KEY_KIND = /^(?:api|access|secret|private|encryption|signing|auth|master|session|license|shared|webhook|hmac|aes|jwt|admin|service|role|bot|deploy|ssh)$/;
/** token_expires_at and has_password describe a secret, but hold none. */
const ABOUT = /^(?:at|on|date|time|expires?|expiry|expiration|exp|ttl|age|counts?|num|number|total|used|usage|limits?|max|min|types?|kind|ids?|names?|length|len|size|status|state|enabled|required|valid|exists|present|set|ur[il]|endpoint|path|file|dir|domain|issuer|audience|scopes?|alg|algo|algorithm|version|policy|strength|hint|attempts|errors?|provider|source|owner|format|field|header|prefix|costs?|price|budget|rate|per)$/;
const QUESTION = /^(?:has|is|needs|requires?|uses?|allow|no|show|num|count|max|min)$/;

const known = new Map();

/** Whether a field, variable, option or column with this name holds a secret. */
export function isSecretName(name) {
  if (!known.has(name)) known.set(name, judge(name));
  return known.get(name);
}

function judge(name) {
  const words = name.replace(/([a-z\d])([A-Z])/g, "$1 $2").replace(/([A-Z])([A-Z][a-z])/g, "$1 $2").toLowerCase().split(/[^a-z\d]+/).filter(Boolean);
  // STRIPE_KEY and every other *_KEY variable, except public ones.
  const variable = /^[A-Z][A-Z\d]*(?:_[A-Z\d]+)+$/.test(name) && !/PUBLI|PRIMARY|FOREIGN|CACHE/.test(name);
  const last = words.findLastIndex((w, i) => SECRET_WORD.test(w) || /^(?:pass|pwd)$/.test(w) || (w === "key" && i > 0 && (variable || KEY_KIND.test(words[i - 1]))));
  return last >= 0 && !QUESTION.test(words[0]) && !words.slice(last + 1).some((w) => ABOUT.test(w));
}

/** Words, placeholders and code in place of a secret help to find a mistake, so they stay. */
const HARMLESS = new RegExp(
  "^(?:" +
    "null|none|nil|undefined|nan|true|false|yes|no|on|off|ok|empty|missing|unset|invalid|expired|required|changed|await|new|function" +
    "|\\*+|x{3,}|\\.{3}|%[sdv]|%\\w+%|\\{\\w*\\}|<[^>]*>|\\[[\\w -]*\\]|\\$\\{?\\w+\\}?|\\$\\(.*\\)" +
    "|(?:process\\.env|import\\.meta\\.env|os\\.environ|env)[.([].*|(?:req|request|this|self|config|cfg|settings|options|opts|props|ctx|context|params|args)\\.[\\w.]+" +
    "|[\\w.]+\\([^\"'`]*\\)" +
    ")?$",
  "i"
);

function isHarmless(name, value) {
  if (HARMLESS.test(value)) return true;
  // "token: 512" and "pass: 12" are counts, and PWD is the current folder.
  if (/^[\d.,]+$/.test(value)) return /(?:token|^pass)$/i.test(name);
  return /^(?:OLD)?PWD$/i.test(name) && /^(?:\/|~|[A-Z]:)/i.test(value);
}

/** The value of a database column, hidden if its name, or a part of an expression like hex(token), is secret. */
export function maskCell(name, value) {
  if (value === null || ![name, ...(name.match(/\w+/g) || [])].some(isSecretName)) return value;
  const number = typeof value === "number" || value.int !== undefined;
  // An expression such as length(token) gives a number, and that is no secret.
  return (number && /\W/.test(name)) || isHarmless(name, String(value.int ?? value)) ? value : HIDDEN;
}

// A name and its separator: password=, --token=, "token":, $config['secret'] =>, API key:
const FIELD = /(?<![\w.]|[\w.]-)((?:(?:api|access|secret|private|auth|bot|session) )?[a-z_][\w.-]{0,80})((?:\\*["'`])?\]?[ \t]*(?::=|=>|[:=])[ \t]*)/gi;
const VALUE = new RegExp(
  [
    `(\\\\+["'])(.*?)(?=\\1|$)`, // JSON inside a string: \"name\":\"value\"
    `("(?:[^"\\\\\\n]|\\\\.)*"?|'(?:[^'\\\\\\n]|\\\\.)*'?|\`[^\`\\n]*\`?)`,
    `(\\w+\\((?:"(?:[^"\\\\\\n]|\\\\.)*"|[^()"\\n])*\\)?|\\[[^\\]]{0,5000}\\]?)`, // Some("value") and lists
    `((?:(?![&;,]\\s*["']?[\\w.-]{1,80}["']?\\s*[:=])[^\\s"'\`<>])+)`, // up to a space or the next name=
  ].join("|"),
  "ym"
);

function maskFields(text) {
  let out = "";
  let done = 0;
  for (const m of text.matchAll(FIELD)) {
    const at = m.index + m[0].length;
    const name = m[1].replace(/ /g, "_");
    if (at < done || !isSecretName(name)) continue;
    VALUE.lastIndex = at;
    const v = VALUE.exec(text);
    if (!v) continue;
    const [whole, nestedQuote, nested, quoted, group, plain] = v;
    let hidden = HIDDEN;
    if (nestedQuote) {
      if (isHarmless(name, nested)) continue;
      hidden = nestedQuote + HIDDEN;
    } else if (quoted) {
      const quote = quoted[0];
      const closed = quoted.length > 1 && quoted.endsWith(quote);
      if (isHarmless(name, quoted.slice(1, closed ? -1 : undefined))) continue;
      hidden = quote + HIDDEN + (closed ? quote : "");
    } else if (group) {
      if (isHarmless(name, group)) continue;
    } else {
      if (plain.startsWith("{")) continue; // the fields inside have names of their own
      const bare = plain.replace(/[,;)}\]]+$/, "");
      // "Invalid token: signature does not match" is a sentence, not a value.
      const sentence = /:[ \t]+$/.test(m[2]) && /^[a-z]{2,15}$/.test(bare) && /^ [a-z]/.test(text.slice(at + plain.length, at + plain.length + 2));
      if (sentence || isHarmless(name, plain) || isHarmless(name, bare)) continue;
      hidden += plain.slice(bare.length);
    }
    out += text.slice(done, at) + hidden;
    done = at + whole.length;
  }
  return out + text.slice(done);
}

const OPTION = /(?<![\w-])(--?[a-z][\w-]{0,80})([ \t]+)(?!-)("[^"\n]*"?|'[^'\n]*'?|\S+)/gi;
// Both go on to the end of the line: variables, whose value can contain spaces, and headers.
const VARIABLE = /^([+>\s]*(?:export\s+)?)([A-Z][A-Z\d_]*)(=)(.*)$/gm;
const HEADER = /\b((?:proxy-)?authorization|(?:set-)?cookie)(:[ \t]*)(?![ \t"'{[])([^"'\n]+)/gi;

function maskPrivateKeys(text) {
  const out = text.replace(KEY_BLOCK, "<private key>");
  const end = out.match(KEY_END);
  if (!end) return out;
  // Only the end of a key is there, as in the last lines of a log.
  const before = out.slice(0, end.index).split("\n").slice(0, -1);
  while (before.length && /[A-Za-z0-9+/=]{40,}\s*$/.test(before.at(-1))) before.pop();
  return [...before, `<private key>${out.slice(end.index + end[0].length)}`].join("\n");
}

/** Hides everything in `text` that looks like a secret or belongs to a name such as password or token. */
export function maskSecrets(text) {
  let out = text.includes("PRIVATE KEY") ? maskPrivateKeys(text) : text;
  out = out.replace(WEBHOOK, `$1${HIDDEN}`).replace(URL_LOGIN, `$1${HIDDEN}@`).replace(DSN_LOGIN, `${HIDDEN}@`);
  for (const pattern of TOKENS) out = out.replace(pattern, HIDDEN);
  out = out.replace(SCHEME, `$1$2${HIDDEN}`);
  const rest = (whole, before, name, gap, value) => (!isSecretName(name) || isHarmless(name, value.trim().replace(/^(["'])(.*)\1$/, "$2")) ? whole : before + name + gap + HIDDEN);
  out = out.replace(HEADER, (whole, name, gap, value) => rest(whole, "", name, gap, value));
  out = out.replace(VARIABLE, rest);
  out = out.replace(OPTION, (whole, name, gap, value) => rest(whole, "", name, gap, value));
  return maskFields(out);
}
