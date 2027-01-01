/** "1 account" or "3 accounts". Pass a plural only when it is not just an added s. */
export function plural(count: number, singular: string, many = `${singular}s`): string {
  return `${count.toLocaleString("en-GB")} ${count === 1 ? singular : many}`;
}
