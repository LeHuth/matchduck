/** Close enough to count as the same text: case, punctuation, and Straße/Str. ignored. */
const normalize = (value: string) =>
  value
    .toLowerCase()
    .replace(/stra(ss|ß)e/g, "str")
    .replace(/[^\p{L}\p{N}]/gu, "");

/** Whether a reference value differs from the customer's; an empty reference value doesn't count. */
export const differs = (theirs: string, ours: string) => Boolean(theirs) && normalize(theirs) !== normalize(ours);
