import type { Palette, Token } from "./palette";
import type { Variant } from "./variant";

export interface SyntaxTheme {
  name: string;
  type: Variant;
  colors: Record<string, string>;
  tokenColors: { scope: string[]; settings: { foreground: string } }[];
}

const SCOPES: ReadonlyArray<readonly [Token, readonly string[]]> = [
  ["comment", ["comment"]],
  ["punctuation", ["punctuation"]],
  ["keyword", ["keyword", "storage"]],
  ["operator", ["keyword.operator"]],
  ["namespace", ["entity.name.namespace", "entity.name.package"]],
  ["string", ["string", "punctuation.definition.string"]],
  ["escape", ["constant.character.escape", "constant.other.placeholder"]],
  ["constant", ["constant", "support.constant", "variable.other.enummember"]],
  ["number", ["constant.numeric"]],
  [
    "function",
    ["entity.name.function", "support.function", "meta.function-call"],
  ],
  [
    "type",
    ["entity.name.type", "entity.name.class", "support.class", "support.type"],
  ],
  ["attribute", ["entity.other.attribute-name", "meta.annotation"]],
  [
    "property",
    [
      "variable.other.property",
      "variable.other.member",
      "support.variable.property",
    ],
  ],
  ["tag", ["entity.name.tag"]],
  ["variable", ["variable"]],
  ["parameter", ["variable.parameter"]],
  ["error", ["invalid"]],
];

export function syntaxTheme(palette: Palette): SyntaxTheme {
  return {
    name: palette.slug,
    type: palette.variant,
    colors: {
      "editor.background": palette.toolkit.surfaceVariant,
      "editor.foreground": palette.toolkit.text,
    },
    tokenColors: SCOPES.map(([token, scope]) => ({
      scope: [...scope],
      settings: { foreground: palette.syntax[token] },
    })),
  };
}
