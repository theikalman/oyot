// What WorkspaceShell shares with the page inside it, for a page that heads
// itself (see PageHead.svelte): the header that would hold these is not
// drawn then.

export const WORKSPACE_SHELL = Symbol('workspace-shell');

export interface WorkspaceShellContext {
    readonly sidebarCollapsed: boolean;
    showSidebar(): void;
    /** The button that brings the sidebar back, for focus to go to when it hides. */
    setSidebarToggle(button: HTMLButtonElement | null): void;
}
