// How the quick switcher reads what is typed, and moves between its groups.

export interface SwitcherQuery {
    /** `>` first: the commands, rather than notes, journals and tags. */
    commands: boolean;
    /** What is typed, without the `>`, trimmed. */
    text: string;
}

export function parseQuery(raw: string): SwitcherQuery {
    const trimmed = raw.trimStart();
    if (trimmed.startsWith('>')) return { commands: true, text: trimmed.slice(1).trim() };
    return { commands: false, text: raw.trim() };
}

/**
 * The row Tab moves to: the first of the next group, or with Shift the first
 * of this group, or of the one before when already on the first. Round from
 * the last group to the first, and back. `groups` is each row's group, in
 * order.
 */
export function groupStep(groups: readonly string[], selected: number, back: boolean): number {
    if (groups.length === 0) return 0;
    const starts: number[] = [];
    groups.forEach((group, i) => {
        if (i === 0 || groups[i - 1] !== group) starts.push(i);
    });
    let here = 0;
    for (let i = 0; i < starts.length; i++) if (starts[i] <= selected) here = i;
    if (!back) return starts[(here + 1) % starts.length];
    if (starts[here] < selected) return starts[here];
    return starts[(here - 1 + starts.length) % starts.length];
}
