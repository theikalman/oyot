// Letting AI assistants reach Oyot over MCP (ADR 0037).
//
// Rust holds the setting and serves the clients; the page only reads it and
// changes it, and shows what a client has to be told to launch.

import { invoke } from '@tauri-apps/api/core';

export type McpAccess = 'off' | 'read_only' | 'read_write';

export interface McpSettings {
    access: McpAccess;
    /** What a client launches: this app's binary, with `args`. */
    command: string;
    args: string[];
    /** Assistants connected now. */
    clients: number;
}

export function getMcpSettings(): Promise<McpSettings> {
    return invoke<McpSettings>('get_mcp_settings');
}

export function setMcpAccess(access: McpAccess): Promise<void> {
    return invoke<void>('set_mcp_access', { access });
}

/** The command a client is told to launch, quoted for a shell if it needs to be. */
export function launchLine(settings: McpSettings): string {
    const quote = (part: string) => (/[\s"'\\]/.test(part) ? JSON.stringify(part) : part);
    return [settings.command, ...settings.args].map(quote).join(' ');
}

/**
 * What goes in Claude Desktop's `claude_desktop_config.json`, which it opens
 * from Settings, Developer, Edit Config. Merged by hand into whatever servers
 * are there already, so it is the whole file only when there are none.
 */
export function claudeDesktopConfig(settings: McpSettings): string {
    return JSON.stringify(
        { mcpServers: { oyot: { command: settings.command, args: settings.args } } },
        null,
        2,
    );
}

/** The command that adds Oyot to Claude Code, for every project of this user. */
export function claudeCodeCommand(settings: McpSettings): string {
    return `claude mcp add --scope user oyot -- ${launchLine(settings)}`;
}

/**
 * What goes in Cursor's `mcp.json`: `~/.cursor/mcp.json` for every project,
 * or `.cursor/mcp.json` in one. Same shape as Claude Desktop's file.
 */
export function cursorConfig(settings: McpSettings): string {
    return claudeDesktopConfig(settings);
}

/** What goes in VS Code's `mcp.json`, which names its servers under `servers`. */
export function vscodeConfig(settings: McpSettings): string {
    return JSON.stringify(
        {
            servers: {
                oyot: { type: 'stdio', command: settings.command, args: settings.args },
            },
        },
        null,
        2,
    );
}

/**
 * The command that adds Oyot to VS Code's user profile. The JSON sits in
 * single quotes for a POSIX shell, so a quote inside it is closed, escaped
 * and reopened.
 */
export function vscodeCommand(settings: McpSettings): string {
    const json = JSON.stringify({
        name: 'oyot',
        type: 'stdio',
        command: settings.command,
        args: settings.args,
    });
    return `code --add-mcp '${json.replace(/'/g, `'\\''`)}'`;
}

/** The command that adds Oyot to the Codex CLI. */
export function codexCommand(settings: McpSettings): string {
    return `codex mcp add oyot -- ${launchLine(settings)}`;
}

/**
 * What goes in `~/.codex/config.toml`. A JSON string is also a valid TOML
 * basic string, so it carries a path with spaces or backslashes as it is.
 */
export function codexConfig(settings: McpSettings): string {
    const args = settings.args.map((arg) => JSON.stringify(arg)).join(', ');
    return [
        '[mcp_servers.oyot]',
        `command = ${JSON.stringify(settings.command)}`,
        `args = [${args}]`,
    ].join('\n');
}

export type McpClient = 'claude_desktop' | 'claude_code' | 'cursor' | 'vscode' | 'codex' | 'other';

export const MCP_CLIENTS: readonly { value: McpClient; label: string }[] = [
    { value: 'claude_desktop', label: 'Claude Desktop' },
    { value: 'claude_code', label: 'Claude Code' },
    { value: 'cursor', label: 'Cursor' },
    { value: 'vscode', label: 'VS Code' },
    { value: 'codex', label: 'Codex' },
    { value: 'other', label: 'Another assistant' },
];

export interface McpSetup {
    /** What to do with the snippets, in a sentence or two. */
    steps: string;
    /** Each is copied whole: a file's contents, or a command to run. */
    snippets: { title: string | undefined; text: string }[];
}

/** What to tell the user, and what to copy, to connect one client. */
export function setupFor(client: McpClient, settings: McpSettings): McpSetup {
    switch (client) {
        case 'claude_desktop':
            return {
                steps:
                    'In Claude Desktop, open Settings, then Developer, then Edit Config. ' +
                    'Add this to the file, and restart Claude Desktop.',
                snippets: [{ title: undefined, text: claudeDesktopConfig(settings) }],
            };
        case 'claude_code':
            return {
                steps: 'Run this once in a terminal.',
                snippets: [{ title: undefined, text: claudeCodeCommand(settings) }],
            };
        case 'cursor':
            return {
                steps:
                    'Add this to ~/.cursor/mcp.json, or to .cursor/mcp.json in one project, ' +
                    "merged into any servers already there. Then turn Oyot on in Cursor's MCP settings.",
                snippets: [{ title: undefined, text: cursorConfig(settings) }],
            };
        case 'vscode':
            return {
                steps:
                    'Run this command in a terminal (Bash or Zsh). Or run MCP: Open User ' +
                    'Configuration in VS Code and add the file contents instead.',
                snippets: [
                    { title: 'Command', text: vscodeCommand(settings) },
                    { title: 'mcp.json', text: vscodeConfig(settings) },
                ],
            };
        case 'codex':
            return {
                steps:
                    'Run this once in a terminal. Or add the config to ~/.codex/config.toml. ' +
                    'The Codex app and IDE extension share it.',
                snippets: [
                    { title: 'Command', text: codexCommand(settings) },
                    { title: 'config.toml', text: codexConfig(settings) },
                ],
            };
        case 'other':
            return {
                steps: 'Give it this command to start, as a local MCP server.',
                snippets: [{ title: undefined, text: launchLine(settings) }],
            };
    }
}

/** How many assistants are connected, in words. */
export function connectedLine(clients: number): string {
    if (clients === 0) return 'No assistant is connected';
    return clients === 1 ? '1 assistant is connected' : `${clients} assistants are connected`;
}
