/**
 * A `$` also starts shell and PHP variables ($HOME) and prices ($5), so it only closes math when it
 * cannot be the start of another one:
 * - `$n$th`, `$f$(x)`: a letter or bracket may follow if the math ends in a letter, digit or bracket
 * - `$x$, `: otherwise no letter, digit or bracket may follow
 * - `$ x $`: spaces inside are fine on both sides, but not on one side only
 */
const inlineDollars =
  String.raw`\$(?:(?!\s)[^$\n]*(?:[\w)\]}](?=\$[A-Za-z(])|[^\s$](?=\$(?![\w{(])))|[ \t][^$\n]*[^\s$][ \t](?=\$(?![\w{(])))\$`;

/** Only marked math is rendered: $...$, \(...\), $$...$$ or \[...\]. Unmarked text may be code. No groups. */
export const MATH_PATTERN = String.raw`\$\$[\s\S]+?\$\$|${inlineDollars}|\\\([\s\S]+?\\\)|\\\[[\s\S]+?\\\]`;
