import type { languages } from "monaco-editor/editor/editor.api";

export const SMALI_LANGUAGE_ID = "smali";

export const smaliLanguage: languages.IMonarchLanguage = {
  defaultToken: "",
  tokenPostfix: ".smali",
  keywords: [
    "public",
    "private",
    "protected",
    "static",
    "final",
    "synchronized",
    "volatile",
    "transient",
    "native",
    "interface",
    "abstract",
    "strict",
    "synthetic",
    "annotation",
    "enum",
    "constructor",
    "bridge",
    "varargs",
    "declared-synchronized",
    "system",
    "build",
    "runtime",
  ],
  tokenizer: {
    root: [
      [/#.*$/, "comment"],
      [/^\s*\.[a-z-]+/, "keyword"],
      [/"/, "string", "@string"],
      [/'(?:[^'\\]|\\.)'/, "string"],
      [/\b[vp]\d+\b/, "variable"],
      [/:[A-Za-z_][\w$]*/, "tag"],
      [/\[*L[^;\s]+;/, "type"],
      [/\[+[ZBSCIJFDV]\b/, "type"],
      [/-?0x[0-9a-fA-F]+[LtsTS]?\b/, "number"],
      [/-?\d+(?:\.\d+)?[LtsTSfFdD]?\b/, "number"],
      [/[a-z][a-z0-9]*(?:[-/][a-z0-9-]+)*/, { cases: { "@keywords": "keyword", "@default": "identifier" } }],
      [/->|[{}(),]/, "delimiter"],
    ],
    string: [
      [/[^\\"]+/, "string"],
      [/\\./, "string.escape"],
      [/"/, "string", "@pop"],
    ],
  },
};
